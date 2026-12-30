use crate::bank_csv::parse_swedish_bank_csv;
use crate::db::{AccountRepository, TemplateRepository, VerifierRepository};
use crate::models::{CreateVerifierWithTransactions, NewVerifierLine, Verifier};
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

#[derive(Debug, Clone, FromRow)]
pub struct BankRuleRow {
    pub id: i64,
    pub name: String,
    pub pattern: String,
    pub direction: String,
    pub template_id: i64,
    pub description_override: String,
    pub priority: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankRule {
    pub id: i64,
    pub name: String,
    pub pattern: String,
    pub direction: String,
    pub template_id: i64,
    pub template_name: String,
    pub description_override: String,
    pub priority: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertBankRule {
    pub name: String,
    pub pattern: String,
    #[serde(default = "default_direction")]
    pub direction: String, // "any" | "in" | "out"
    pub template_id: i64,
    #[serde(default)]
    pub description_override: String,
    #[serde(default = "default_priority")]
    pub priority: i32,
}

fn default_direction() -> String {
    "any".to_string()
}

fn default_priority() -> i32 {
    100
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchedBankRule {
    pub rule_id: Option<i64>,
    pub rule_name: String,
    pub template_id: i64,
    pub template_name: String,
    pub description_override: String,
    pub is_custom_rule: bool,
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
    pub suggested_rule: Option<MatchedBankRule>,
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

        let rules = self.list_rules().await.unwrap_or_default();
        let templates = TemplateRepository::new(self.pool)
            .list()
            .await
            .unwrap_or_default();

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

            let suggested_rule = if matched.is_none() && !r.ignored {
                unmatched_count += 1;
                Self::match_bank_row(&r.description, &r.reference, r.amount_ore, &rules, &templates)
            } else {
                None
            };

            views.push(BankTransactionView {
                id: r.id,
                booking_date: r.booking_date,
                description: r.description,
                amount: ore_to_f64(r.amount_ore),
                balance: r.balance_ore.map(ore_to_f64),
                reference: r.reference,
                ignored: r.ignored,
                matched_verifier: matched,
                suggested_rule,
            });
        }

        Ok(BankOverview {
            transactions: views,
            latest_bank_balance,
            ledger_1930_balance: ore_to_f64(bal_1930_ore),
            unmatched_count,
        })
    }

    /// Match a bank row against custom BankRules first (respecting direction & account-number normalization),
    /// then fall back to template match_keywords.
    fn match_bank_row(
        description: &str,
        reference: &str,
        amount_ore: i64,
        rules: &[BankRule],
        templates: &[crate::models::VerifierTemplate],
    ) -> Option<MatchedBankRule> {
        let hay = format!("{} {}", description, reference).to_lowercase();
        let hay_compact: String = hay
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-' && *c != '.' && *c != ',')
            .collect();

        let matches_pattern = |pattern_csv: &str| -> bool {
            pattern_csv.split(',').any(|raw| {
                let kw = raw.trim().to_lowercase();
                if kw.len() < 2 {
                    return false;
                }
                if hay.contains(&kw) {
                    return true;
                }
                // Account-number / reference friendly match ignoring spaces & dashes (e.g. "8327-9 123 456" == "83279123456")
                let digit_count = kw.chars().filter(|c| c.is_ascii_digit()).count();
                if digit_count >= 4 {
                    let kw_compact: String = kw
                        .chars()
                        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '.' && *c != ',')
                        .collect();
                    if kw_compact.len() >= 4 && hay_compact.contains(&kw_compact) {
                        return true;
                    }
                }
                false
            })
        };

        for rule in rules {
            let dir_ok = match rule.direction.as_str() {
                "in" => amount_ore > 0,
                "out" => amount_ore < 0,
                _ => true,
            };
            if dir_ok && matches_pattern(&rule.pattern) {
                return Some(MatchedBankRule {
                    rule_id: Some(rule.id),
                    rule_name: rule.name.clone(),
                    template_id: rule.template_id,
                    template_name: rule.template_name.clone(),
                    description_override: rule.description_override.clone(),
                    is_custom_rule: true,
                });
            }
        }

        // Fallback: match against verifier_templates.match_keywords
        for tpl in templates {
            if tpl.match_keywords.trim().is_empty() {
                continue;
            }
            if matches_pattern(&tpl.match_keywords) {
                return Some(MatchedBankRule {
                    rule_id: None,
                    rule_name: tpl.name.clone(),
                    template_id: tpl.id,
                    template_name: tpl.name.clone(),
                    description_override: String::new(),
                    is_custom_rule: false,
                });
            }
        }

        None
    }

    pub async fn list_rules(&self) -> CoreResult<Vec<BankRule>> {
        let rows: Vec<(i64, String, String, String, i64, String, String, i32, String)> =
            sqlx::query_as(
                r#"
                SELECT r.id, r.name, r.pattern, r.direction, r.template_id, t.name,
                       r.description_override, r.priority, r.created_at
                FROM bank_rules r
                JOIN verifier_templates t ON t.id = r.template_id
                ORDER BY r.priority ASC, r.id ASC
                "#,
            )
            .fetch_all(self.pool)
            .await?;

        Ok(rows
            .into_iter()
            .map(
                |(
                    id,
                    name,
                    pattern,
                    direction,
                    template_id,
                    template_name,
                    description_override,
                    priority,
                    created_at,
                )| BankRule {
                    id,
                    name,
                    pattern,
                    direction,
                    template_id,
                    template_name,
                    description_override,
                    priority,
                    created_at,
                },
            )
            .collect())
    }

    pub async fn create_rule(&self, req: UpsertBankRule) -> CoreResult<BankRule> {
        if req.name.trim().is_empty() || req.pattern.trim().is_empty() {
            return Err(CoreError::Validation(
                "Regelnamn och söktext/kontonummer krävs".to_string(),
            ));
        }
        if !matches!(req.direction.as_str(), "any" | "in" | "out") {
            return Err(CoreError::Validation("Ogiltig riktning".to_string()));
        }
        let tpl = TemplateRepository::new(self.pool)
            .get_by_id(req.template_id)
            .await?;

        let row = sqlx::query_as::<_, BankRuleRow>(
            r#"
            INSERT INTO bank_rules (name, pattern, direction, template_id, description_override, priority)
            VALUES (?, ?, ?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(req.name.trim())
        .bind(req.pattern.trim())
        .bind(&req.direction)
        .bind(req.template_id)
        .bind(req.description_override.trim())
        .bind(req.priority)
        .fetch_one(self.pool)
        .await?;

        Ok(BankRule {
            id: row.id,
            name: row.name,
            pattern: row.pattern,
            direction: row.direction,
            template_id: row.template_id,
            template_name: tpl.name,
            description_override: row.description_override,
            priority: row.priority,
            created_at: row.created_at,
        })
    }

    pub async fn update_rule(&self, id: i64, req: UpsertBankRule) -> CoreResult<BankRule> {
        if req.name.trim().is_empty() || req.pattern.trim().is_empty() {
            return Err(CoreError::Validation(
                "Regelnamn och söktext/kontonummer krävs".to_string(),
            ));
        }
        if !matches!(req.direction.as_str(), "any" | "in" | "out") {
            return Err(CoreError::Validation("Ogiltig riktning".to_string()));
        }
        let tpl = TemplateRepository::new(self.pool)
            .get_by_id(req.template_id)
            .await?;

        let row = sqlx::query_as::<_, BankRuleRow>(
            r#"
            UPDATE bank_rules
            SET name = ?, pattern = ?, direction = ?, template_id = ?, description_override = ?, priority = ?
            WHERE id = ?
            RETURNING *
            "#,
        )
        .bind(req.name.trim())
        .bind(req.pattern.trim())
        .bind(&req.direction)
        .bind(req.template_id)
        .bind(req.description_override.trim())
        .bind(req.priority)
        .bind(id)
        .fetch_optional(self.pool)
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("Bankregel {} hittades inte", id)))?;

        Ok(BankRule {
            id: row.id,
            name: row.name,
            pattern: row.pattern,
            direction: row.direction,
            template_id: row.template_id,
            template_name: tpl.name,
            description_override: row.description_override,
            priority: row.priority,
            created_at: row.created_at,
        })
    }

    pub async fn delete_rule(&self, id: i64) -> CoreResult<()> {
        sqlx::query("DELETE FROM bank_rules WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    /// 1-click quick-book a bank transaction using a template (or matched bank rule),
    /// atomically creating the balanced verifier and linking it to the bank row.
    pub async fn quick_book(
        &self,
        bank_tx_id: i64,
        template_id: i64,
        description_override: Option<&str>,
        fiscal_year_id: Option<i64>,
    ) -> CoreResult<Verifier> {
        let row = sqlx::query_as::<_, BankTransactionRow>(
            "SELECT * FROM bank_transactions WHERE id = ?",
        )
        .bind(bank_tx_id)
        .fetch_optional(self.pool)
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("Bankrad {} hittades inte", bank_tx_id)))?;

        if row.verifier_id.is_some() {
            return Err(CoreError::Validation(
                "Bankraden är redan kopplad till ett verifikat".to_string(),
            ));
        }

        let tpl_repo = TemplateRepository::new(self.pool);
        let tpl = tpl_repo.get_by_id(template_id).await?;
        let abs_sek = format_ore_to_sek(row.amount_ore.abs());
        let lines = tpl_repo.apply_template(&tpl, &abs_sek).await?;

        let tx_date = NaiveDate::parse_from_str(&row.booking_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt bokföringsdatum på bankrad".to_string()))?;

        let desc = description_override
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(row.description.trim())
            .to_string();

        let (ver, _) = VerifierRepository::new(self.pool)
            .create_with_transactions(CreateVerifierWithTransactions {
                series: tpl.default_series.clone(),
                number: None,
                transaction_date: tx_date,
                description: desc,
                external_reference: if row.reference.trim().is_empty() {
                    None
                } else {
                    Some(row.reference.clone())
                },
                fiscal_year_id,
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: lines,
            })
            .await?;

        let _ = tpl_repo.increment_usage(tpl.id).await;
        self.link_verifier(bank_tx_id, ver.id).await?;

        Ok(ver)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{initialize_database, FiscalYearRepository};
    use crate::models::NewFiscalYear;

    #[tokio::test]
    async fn test_bank_rules_sjv_and_account_number_direction_matching() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let fy = FiscalYearRepository::new(&pool)
            .create(NewFiscalYear {
                start_date: "2026-01-01".to_string(),
                end_date: "2026-12-31".to_string(),
                description: "2026".to_string(),
                is_active: true,
            })
            .await
            .unwrap();

        let bank_repo = BankRepository::new(&pool);
        let templates = TemplateRepository::new(&pool).list().await.unwrap();
        let deposit_tpl = templates
            .iter()
            .find(|t| t.name == "Egen insättning")
            .unwrap();
        let withdrawal_tpl = templates.iter().find(|t| t.name == "Eget uttag").unwrap();

        // Add custom rules for same private account number with different directions!
        bank_repo
            .create_rule(UpsertBankRule {
                name: "Egen insättning privatkonto".to_string(),
                pattern: "8327-9 123 456".to_string(),
                direction: "in".to_string(),
                template_id: deposit_tpl.id,
                description_override: "Egen insättning från privatkonto".to_string(),
                priority: 5,
            })
            .await
            .unwrap();

        bank_repo
            .create_rule(UpsertBankRule {
                name: "Eget uttag privatkonto".to_string(),
                pattern: "8327-9 123 456".to_string(),
                direction: "out".to_string(),
                template_id: withdrawal_tpl.id,
                description_override: "Eget uttag till privatkonto".to_string(),
                priority: 6,
            })
            .await
            .unwrap();

        // Import Swedish CSV with SJV grant + incoming & outgoing transfers referencing 83279123456
        let csv = "Bokföringsdag;Beskrivning;Referens;Belopp;Saldo\n\
2026-01-23;Stöd SJV;SJV2026;15000,00;31000,00\n\
2026-02-01;Överföring via internet;83279123456;5000,00;36000,00\n\
2026-02-15;Överföring via internet;83279123456;-2000,00;34000,00\n";

        let imp = bank_repo.import_csv(csv.as_bytes()).await.unwrap();
        assert_eq!(imp.imported, 3);

        let ov = bank_repo.overview(Some(fy.id)).await.unwrap();
        assert_eq!(ov.unmatched_count, 3);

        let sjv = ov
            .transactions
            .iter()
            .find(|t| t.description.contains("Stöd SJV"))
            .unwrap();
        let sjv_rule = sjv.suggested_rule.as_ref().expect("SJV rule should match");
        assert!(sjv_rule.is_custom_rule);
        assert!(sjv_rule.rule_name.contains("SJV"));

        let dep = ov
            .transactions
            .iter()
            .find(|t| t.amount == 5000.0)
            .unwrap();
        assert_eq!(
            dep.suggested_rule.as_ref().unwrap().rule_name,
            "Egen insättning privatkonto"
        );

        let wdr = ov
            .transactions
            .iter()
            .find(|t| t.amount == -2000.0)
            .unwrap();
        assert_eq!(
            wdr.suggested_rule.as_ref().unwrap().rule_name,
            "Eget uttag privatkonto"
        );

        // Quick-book the SJV grant and verify it balances & links automatically
        let ver = bank_repo
            .quick_book(
                sjv.id,
                sjv_rule.template_id,
                Some(&sjv_rule.description_override),
                Some(fy.id),
            )
            .await
            .unwrap();
        assert_eq!(ver.description, "Stöd Jordbruksverket (momsfritt)");

        let ov_after = bank_repo.overview(Some(fy.id)).await.unwrap();
        assert_eq!(ov_after.unmatched_count, 2);
    }
}
