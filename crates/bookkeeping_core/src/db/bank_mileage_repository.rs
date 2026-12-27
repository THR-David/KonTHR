use crate::bank_csv::parse_swedish_bank_csv;
use crate::db::{AccountRepository, VerifierRepository};
use crate::models::{CreateVerifierWithTransactions, NewVerifierLine};
use crate::money::{format_ore_to_sek, ore_to_f64, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

// ===== Bank Reconciliation =====

#[derive(Debug, Clone, FromRow)]
pub struct BankTransactionRow {
    pub id: i64,
    pub booking_date: String,
    pub description: String,
    pub amount_ore: i64,
    pub balance_ore: Option<i64>,
    pub reference: String,
    pub verifier_id: Option<i64>,
    pub ignored: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchedVerifierRef {
    pub id: i64,
    pub series: String,
    pub number: i32,
    pub description: String,
    pub exact_link: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankTransactionView {
    pub id: i64,
    pub booking_date: String,
    pub description: String,
    pub amount: f64,
    pub balance: Option<f64>,
    pub reference: String,
    pub ignored: bool,
    pub matched_verifier: Option<MatchedVerifierRef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankImportSummary {
    pub imported: usize,
    pub duplicates_skipped: usize,
    pub total_in_file: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankOverview {
    pub transactions: Vec<BankTransactionView>,
    pub latest_bank_balance: Option<f64>,
    pub ledger_1930_balance: f64,
    pub unmatched_count: usize,
}

pub struct BankRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> BankRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn import_csv(&self, bytes: &[u8]) -> CoreResult<BankImportSummary> {
        let parsed = parse_swedish_bank_csv(bytes).map_err(CoreError::Validation)?;
        let total = parsed.len();
        let mut imported = 0usize;
        let mut skipped = 0usize;

        for (idx, row) in parsed.iter().enumerate() {
            let dedup_key = format!(
                "{}|{}|{}|{}|{}",
                row.booking_date,
                row.amount_ore,
                row.description.trim().to_lowercase(),
                row.balance_ore.map(|b| b.to_string()).unwrap_or_default(),
                if row.balance_ore.is_none() {
                    format!("{}-{}", row.reference, idx)
                } else {
                    row.reference.clone()
                }
            );

            let res = sqlx::query(
                r#"
                INSERT OR IGNORE INTO bank_transactions (
                    booking_date, description, amount_ore, balance_ore, reference, dedup_key
                )
                VALUES (?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(&row.booking_date)
            .bind(&row.description)
            .bind(row.amount_ore)
            .bind(row.balance_ore)
            .bind(&row.reference)
            .bind(&dedup_key)
            .execute(self.pool)
            .await?;

            if res.rows_affected() > 0 {
                imported += 1;
            } else {
                skipped += 1;
            }
        }

        Ok(BankImportSummary {
            imported,
            duplicates_skipped: skipped,
            total_in_file: total,
        })
    }

    pub async fn overview(&self, fiscal_year_id: Option<i64>) -> CoreResult<BankOverview> {
        let raw_rows = sqlx::query_as::<_, BankTransactionRow>(
            "SELECT * FROM bank_transactions ORDER BY booking_date DESC, id DESC LIMIT 500",
        )
        .fetch_all(self.pool)
        .await?;

        // Load all 1930 ledger transactions for auto-matching
        let ledger_txs: Vec<(i64, String, i32, String, String, String)> = sqlx::query_as(
            r#"
            SELECT v.id, v.series, v.number, v.transaction_date, v.description, t.amount
            FROM transactions t
            JOIN verifiers v ON v.id = t.verifier_id
            JOIN accounts a ON a.id = t.account_id
            WHERE a.account_number = 1930
            "#,
        )
        .fetch_all(self.pool)
        .await?;

        let parsed_ledger: Vec<(i64, String, i32, Option<NaiveDate>, String, i64)> = ledger_txs
            .into_iter()
            .map(|(vid, ser, num, date, desc, amt)| {
                (
                    vid,
                    ser,
                    num,
                    NaiveDate::parse_from_str(&date, "%Y-%m-%d").ok(),
                    desc,
                    parse_sek_to_ore(&amt).unwrap_or(0),
                )
            })
            .collect();

        // Compute 1930 closing balance for the active fiscal year
        let mut bal_1930_ore: i64 = 0;
        if let Some(fy_id) = fiscal_year_id {
            let obs: Vec<(String,)> = sqlx::query_as(
                "SELECT ob.amount FROM opening_balances ob JOIN accounts a ON a.id = ob.account_id WHERE ob.fiscal_year_id = ? AND a.account_number = 1930",
            )
            .bind(fy_id)
            .fetch_all(self.pool)
            .await?;
            for (amt,) in obs {
                bal_1930_ore += parse_sek_to_ore(&amt).unwrap_or(0);
            }
            let fy_txs: Vec<(String,)> = sqlx::query_as(
                "SELECT t.amount FROM transactions t JOIN verifiers v ON v.id = t.verifier_id JOIN accounts a ON a.id = t.account_id WHERE v.fiscal_year_id = ? AND a.account_number = 1930",
            )
            .bind(fy_id)
            .fetch_all(self.pool)
            .await?;
            for (amt,) in fy_txs {
                bal_1930_ore += parse_sek_to_ore(&amt).unwrap_or(0);
            }
        }

        let latest_bank_balance = raw_rows
            .iter()
            .find_map(|r| r.balance_ore)
            .map(ore_to_f64);

        let mut unmatched_count = 0usize;
        let mut views = Vec::with_capacity(raw_rows.len());

        for r in raw_rows {
            let mut matched = None;

            if let Some(vid) = r.verifier_id {
                if let Some((id, ser, num, _, desc, _)) =
                    parsed_ledger.iter().find(|(id, _, _, _, _, _)| *id == vid)
                {
                    matched = Some(MatchedVerifierRef {
                        id: *id,
                        series: ser.clone(),
                        number: *num,
                        description: desc.clone(),
                        exact_link: true,
                    });
                }
            } else if let Ok(row_date) = NaiveDate::parse_from_str(&r.booking_date, "%Y-%m-%d") {
                // Auto-match same exact signed amount on 1930 within +-4 days
                if let Some((id, ser, num, _, desc, _)) =
                    parsed_ledger.iter().find(|(_, _, _, ldate, _, lore)| {
                        *lore == r.amount_ore
                            && ldate
                                .map(|d| (d - row_date).num_days().abs() <= 4)
                                .unwrap_or(false)
                    })
                {
                    matched = Some(MatchedVerifierRef {
                        id: *id,
                        series: ser.clone(),
                        number: *num,
                        description: desc.clone(),
                        exact_link: false,
                    });
                }
            }

            if matched.is_none() && !r.ignored {
                unmatched_count += 1;
            }

            views.push(BankTransactionView {
                id: r.id,
                booking_date: r.booking_date,
                description: r.description,
                amount: ore_to_f64(r.amount_ore),
                balance: r.balance_ore.map(ore_to_f64),
                reference: r.reference,
                ignored: r.ignored,
                matched_verifier: matched,
            });
        }

        Ok(BankOverview {
            transactions: views,
            latest_bank_balance,
            ledger_1930_balance: ore_to_f64(bal_1930_ore),
            unmatched_count,
        })
    }

    pub async fn link_verifier(&self, bank_tx_id: i64, verifier_id: i64) -> CoreResult<()> {
        sqlx::query("UPDATE bank_transactions SET verifier_id = ?, ignored = 0 WHERE id = ?")
            .bind(verifier_id)
            .bind(bank_tx_id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_ignored(&self, bank_tx_id: i64, ignored: bool) -> CoreResult<()> {
        sqlx::query("UPDATE bank_transactions SET ignored = ? WHERE id = ?")
            .bind(ignored)
            .bind(bank_tx_id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    pub async fn clear_all(&self) -> CoreResult<()> {
        sqlx::query("DELETE FROM bank_transactions")
            .execute(self.pool)
            .await?;
        Ok(())
    }
}

// ===== Mileage Log (Körjournal — 25 kr/mil Skatteverket standard) =====

#[derive(Debug, Clone, FromRow)]
pub struct MileageTripRow {
    pub id: i64,
    pub fiscal_year_id: Option<i64>,
    pub trip_date: String,
    pub from_location: String,
    pub to_location: String,
    pub purpose: String,
    pub distance_km: f64,
    pub rate_per_mil_ore: i64,
    pub amount_ore: i64,
    pub verifier_id: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MileageTrip {
    pub id: i64,
    pub fiscal_year_id: Option<i64>,
    pub trip_date: String,
    pub from_location: String,
    pub to_location: String,
    pub purpose: String,
    pub distance_km: f64,
    pub rate_per_mil: f64,
    pub amount: f64,
    pub verifier_id: Option<i64>,
    pub created_at: String,
}

impl From<MileageTripRow> for MileageTrip {
    fn from(r: MileageTripRow) -> Self {
        Self {
            id: r.id,
            fiscal_year_id: r.fiscal_year_id,
            trip_date: r.trip_date,
            from_location: r.from_location,
            to_location: r.to_location,
            purpose: r.purpose,
            distance_km: r.distance_km,
            rate_per_mil: ore_to_f64(r.rate_per_mil_ore),
            amount: ore_to_f64(r.amount_ore),
            verifier_id: r.verifier_id,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewMileageTrip {
    pub fiscal_year_id: Option<i64>,
    pub trip_date: String,
    pub from_location: String,
    pub to_location: String,
    pub purpose: String,
    pub distance_km: f64,
    pub rate_per_mil: Option<f64>, // Defaults to 25.0 SEK/mil
}

pub struct MileageRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> MileageRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn list(&self, fiscal_year_id: Option<i64>) -> CoreResult<Vec<MileageTrip>> {
        let rows = if let Some(fy_id) = fiscal_year_id {
            sqlx::query_as::<_, MileageTripRow>(
                "SELECT * FROM mileage_trips WHERE fiscal_year_id = ? OR fiscal_year_id IS NULL ORDER BY trip_date DESC, id DESC",
            )
            .bind(fy_id)
            .fetch_all(self.pool)
            .await?
        } else {
            sqlx::query_as::<_, MileageTripRow>(
                "SELECT * FROM mileage_trips ORDER BY trip_date DESC, id DESC",
            )
            .fetch_all(self.pool)
            .await?
        };
        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn create(&self, req: NewMileageTrip) -> CoreResult<MileageTrip> {
        if req.distance_km <= 0.0 {
            return Err(CoreError::Validation(
                "Sträcka i km måste vara större än 0".to_string(),
            ));
        }
        NaiveDate::parse_from_str(&req.trip_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt datum".to_string()))?;

        let rate_ore = (req.rate_per_mil.unwrap_or(25.0) * 100.0).round() as i64;
        let mil = req.distance_km / 10.0;
        let amount_ore = (mil * (rate_ore as f64)).round() as i64;

        let row = sqlx::query_as::<_, MileageTripRow>(
            r#"
            INSERT INTO mileage_trips (
                fiscal_year_id, trip_date, from_location, to_location, purpose,
                distance_km, rate_per_mil_ore, amount_ore
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(req.fiscal_year_id)
        .bind(&req.trip_date)
        .bind(req.from_location.trim())
        .bind(req.to_location.trim())
        .bind(req.purpose.trim())
        .bind(req.distance_km)
        .bind(rate_ore)
        .bind(amount_ore)
        .fetch_one(self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        let row = sqlx::query_as::<_, MileageTripRow>("SELECT * FROM mileage_trips WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Resa {} hittades inte", id)))?;
        if row.verifier_id.is_some() {
            return Err(CoreError::Validation(
                "En redan bokförd resa kan inte raderas".to_string(),
            ));
        }
        sqlx::query("DELETE FROM mileage_trips WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    /// Book all unbooked mileage trips in the given fiscal year into one balanced verifier (5800 / 2018).
    pub async fn book_unbooked(
        &self,
        fiscal_year_id: i64,
        booking_date: &str,
    ) -> CoreResult<(i64, usize, f64)> {
        let unbooked = sqlx::query_as::<_, MileageTripRow>(
            "SELECT * FROM mileage_trips WHERE (fiscal_year_id = ? OR fiscal_year_id IS NULL) AND verifier_id IS NULL ORDER BY trip_date ASC",
        )
        .bind(fiscal_year_id)
        .fetch_all(self.pool)
        .await?;

        if unbooked.is_empty() {
            return Err(CoreError::Validation(
                "Det finns inga obokförda resor att bokföra".to_string(),
            ));
        }

        let total_ore: i64 = unbooked.iter().map(|t| t.amount_ore).sum();
        let total_km: f64 = unbooked.iter().map(|t| t.distance_km).sum();
        let date = NaiveDate::parse_from_str(booking_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt bokföringsdatum".to_string()))?;

        let acc_repo = AccountRepository::new(self.pool);
        let travel_acc = acc_repo.get_or_create(5800, "Resor").await?;
        let owner_acc = acc_repo
            .get_or_create(2018, "Övriga egna insättningar")
            .await?;

        let (ver, _) = VerifierRepository::new(self.pool)
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: date,
                description: format!(
                    "Milersättning körjournal ({} resor, {:.1} mil)",
                    unbooked.len(),
                    total_km / 10.0
                ),
                external_reference: Some("Körjournal".to_string()),
                fiscal_year_id: Some(fiscal_year_id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine {
                        account_id: travel_acc.id,
                        amount: format_ore_to_sek(total_ore),
                        description: Some(format!("Skattefri milersättning ({:.1} mil)", total_km / 10.0)),
                    },
                    NewVerifierLine {
                        account_id: owner_acc.id,
                        amount: format_ore_to_sek(-total_ore),
                        description: Some("Egen insättning (privat bil)".to_string()),
                    },
                ],
            })
            .await?;

        for trip in &unbooked {
            sqlx::query("UPDATE mileage_trips SET verifier_id = ?, fiscal_year_id = ? WHERE id = ?")
                .bind(ver.id)
                .bind(fiscal_year_id)
                .bind(trip.id)
                .execute(self.pool)
                .await?;
        }

        Ok((ver.id, unbooked.len(), ore_to_f64(total_ore)))
    }
}
