use crate::models::{
    CreateVerifierWithTransactions, NewVerifier, Transaction, UpdateVerifier, Verifier,
    VerifierSummary,
};
use crate::money::{format_ore_to_sek, ore_to_f64, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use chrono::Utc;
use sqlx::SqlitePool;
use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct VerifierListFilter {
    pub fiscal_year_id: Option<i64>,
    pub series: Option<String>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub search: Option<String>,
}

pub struct VerifierRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> VerifierRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, new_verifier: NewVerifier) -> CoreResult<Verifier> {
        let now = Utc::now();

        let result = sqlx::query_as::<_, Verifier>(
            r#"
            INSERT INTO verifiers (
                series, number, transaction_date, registration_date,
                description, external_reference, fiscal_year_id,
                paperless_doc_id, paperless_doc_title,
                created_at, updated_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(new_verifier.series.trim())
        .bind(new_verifier.number)
        .bind(new_verifier.transaction_date.format("%Y-%m-%d").to_string())
        .bind(now.to_rfc3339())
        .bind(new_verifier.description.trim())
        .bind(&new_verifier.external_reference)
        .bind(new_verifier.fiscal_year_id)
        .bind(new_verifier.paperless_doc_id)
        .bind(&new_verifier.paperless_doc_title)
        .bind(now.to_rfc3339())
        .bind(now.to_rfc3339())
        .fetch_one(self.pool)
        .await?;

        Ok(result)
    }

    /// Atomically create a verifier and its balanced transactions in a single SQLite transaction.
    pub async fn create_with_transactions(
        &self,
        payload: CreateVerifierWithTransactions,
    ) -> CoreResult<(Verifier, Vec<Transaction>)> {
        if payload.description.trim().is_empty() {
            return Err(CoreError::Validation("Beskrivning krävs".to_string()));
        }
        if payload.transactions.len() < 2 {
            return Err(CoreError::Validation(
                "Ett verifikat måste ha minst två konteringsrader".to_string(),
            ));
        }

        // Validate amounts & balance in exact ören
        let mut normalized_lines = Vec::with_capacity(payload.transactions.len());
        let mut sum_ore: i64 = 0;
        for line in &payload.transactions {
            if line.account_id <= 0 {
                return Err(CoreError::Validation(
                    "Alla rader måste ha ett giltigt konto".to_string(),
                ));
            }
            let ore = parse_sek_to_ore(&line.amount).map_err(CoreError::Validation)?;
            if ore == 0 {
                return Err(CoreError::Validation(
                    "Belopp på en konteringsrad kan inte vara 0".to_string(),
                ));
            }
            sum_ore += ore;
            normalized_lines.push((line.account_id, format_ore_to_sek(ore), line.description.clone()));
        }

        if sum_ore != 0 {
            return Err(CoreError::Validation(format!(
                "Verifikatet balanserar inte (differens: {} SEK)",
                format_ore_to_sek(sum_ore)
            )));
        }

        // Resolve fiscal year: explicit -> by date -> active
        let date_str = payload.transaction_date.format("%Y-%m-%d").to_string();
        let mut tx = self.pool.begin().await?;

        let fy_id = if let Some(id) = payload.fiscal_year_id {
            let fy: Option<(String, String, bool)> = sqlx::query_as(
                "SELECT start_date, end_date, is_closed FROM fiscal_years WHERE id = ?",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            match fy {
                Some((_, _, true)) => {
                    return Err(CoreError::Validation(
                        "Kan inte bokföra i ett stängt räkenskapsår".to_string(),
                    ));
                }
                Some((start_date, end_date, false)) => {
                    if date_str < start_date || date_str > end_date {
                        return Err(CoreError::Validation(format!(
                            "Bokföringsdatum ({}) ligger utanför valt räkenskapsår ({} – {})",
                            date_str, start_date, end_date
                        )));
                    }
                    Some(id)
                }
                None => {
                    return Err(CoreError::NotFound(format!(
                        "Räkenskapsår {} hittades inte",
                        id
                    )));
                }
            }
        } else {
            let by_date: Option<(i64, bool)> = sqlx::query_as(
                "SELECT id, is_closed FROM fiscal_years WHERE start_date <= ? AND end_date >= ? LIMIT 1",
            )
            .bind(&date_str)
            .bind(&date_str)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some((id, closed)) = by_date {
                if closed {
                    return Err(CoreError::Validation(
                        "Räkenskapsåret för detta datum är stängt".to_string(),
                    ));
                }
                Some(id)
            } else {
                let active: Option<(i64, bool)> =
                    sqlx::query_as("SELECT id, is_closed FROM fiscal_years WHERE is_active = 1 LIMIT 1")
                        .fetch_optional(&mut *tx)
                        .await?;
                match active {
                    Some((_, true)) => {
                        return Err(CoreError::Validation(
                            "Det aktiva räkenskapsåret är stängt".to_string(),
                        ));
                    }
                    Some((id, false)) => Some(id),
                    None => None,
                }
            }
        };

        let series = if payload.series.trim().is_empty() {
            "A".to_string()
        } else {
            payload.series.trim().to_string()
        };

        let number = match payload.number {
            Some(n) if n > 0 => n,
            _ => {
                let max_num: Option<(Option<i32>,)> = if let Some(fid) = fy_id {
                    sqlx::query_as(
                        "SELECT MAX(number) FROM verifiers WHERE series = ? AND fiscal_year_id = ?",
                    )
                    .bind(&series)
                    .bind(fid)
                    .fetch_optional(&mut *tx)
                    .await?
                } else {
                    sqlx::query_as(
                        "SELECT MAX(number) FROM verifiers WHERE series = ? AND fiscal_year_id IS NULL",
                    )
                    .bind(&series)
                    .fetch_optional(&mut *tx)
                    .await?
                };
                max_num.and_then(|(n,)| n).unwrap_or(0) + 1
            }
        };

        let now = Utc::now().to_rfc3339();
        let verifier = sqlx::query_as::<_, Verifier>(
            r#"
            INSERT INTO verifiers (
                series, number, transaction_date, registration_date,
                description, external_reference, fiscal_year_id,
                is_locked, paperless_doc_id, paperless_doc_title,
                created_at, updated_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(&series)
        .bind(number)
        .bind(&date_str)
        .bind(&now)
        .bind(payload.description.trim())
        .bind(&payload.external_reference)
        .bind(fy_id)
        .bind(payload.paperless_doc_id)
        .bind(&payload.paperless_doc_title)
        .bind(&now)
        .bind(&now)
        .fetch_one(&mut *tx)
        .await?;

        let mut created_txs = Vec::with_capacity(normalized_lines.len());
        for (account_id, amount, desc) in normalized_lines {
            let t = sqlx::query_as::<_, Transaction>(
                r#"
                INSERT INTO transactions (verifier_id, account_id, amount, description)
                VALUES (?, ?, ?, ?)
                RETURNING *
                "#,
            )
            .bind(verifier.id)
            .bind(account_id)
            .bind(&amount)
            .bind(&desc)
            .fetch_one(&mut *tx)
            .await?;
            created_txs.push(t);
        }

        tx.commit().await?;
        Ok((verifier, created_txs))
    }

    /// Create a reversal voucher (rättelseverifikat / storno) per Swedish Bokföringslagen
    pub async fn reverse_verifier(&self, id: i64, reason: Option<String>) -> CoreResult<(Verifier, Vec<Transaction>)> {
        let orig = self.get_by_id(id).await?;
        if orig.corrected_by_id.is_some() {
            return Err(CoreError::Validation(
                "Detta verifikat är redan rättat".to_string(),
            ));
        }

        let orig_txs = sqlx::query_as::<_, Transaction>(
            "SELECT * FROM transactions WHERE verifier_id = ? ORDER BY id",
        )
        .bind(id)
        .fetch_all(self.pool)
        .await?;

        if orig_txs.is_empty() {
            return Err(CoreError::Validation(
                "Verifikatet har inga transaktioner att rätta".to_string(),
            ));
        }

        let mut lines = Vec::with_capacity(orig_txs.len());
        for t in &orig_txs {
            let inverted = -t.amount_ore();
            lines.push(crate::models::NewVerifierLine {
                account_id: t.account_id,
                amount: format_ore_to_sek(inverted),
                description: t.description.clone(),
            });
        }

        let desc = match reason {
            Some(r) if !r.trim().is_empty() => {
                format!("Rättelse av {}{}: {}", orig.series, orig.number, r.trim())
            }
            _ => format!("Rättelse (storno) av {}{}: {}", orig.series, orig.number, orig.description),
        };

        let (reversal, rev_txs) = self
            .create_with_transactions(CreateVerifierWithTransactions {
                series: orig.series.clone(),
                number: None,
                transaction_date: orig.transaction_date,
                description: desc,
                external_reference: Some(format!("Storno {}{}", orig.series, orig.number)),
                fiscal_year_id: orig.fiscal_year_id,
                paperless_doc_id: orig.paperless_doc_id,
                paperless_doc_title: orig.paperless_doc_title.clone(),
                transactions: lines,
            })
            .await?;

        // Link original verifier as corrected and locked
        sqlx::query(
            "UPDATE verifiers SET corrected_by_id = ?, is_locked = 1, updated_at = datetime('now') WHERE id = ?",
        )
        .bind(reversal.id)
        .bind(orig.id)
        .execute(self.pool)
        .await?;

        Ok((reversal, rev_txs))
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<Verifier> {
        let verifier = sqlx::query_as::<_, Verifier>("SELECT * FROM verifiers WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Verifikat {} hittades inte", id)))?;

        Ok(verifier)
    }

    pub async fn list(&self, series_filter: Option<&str>) -> CoreResult<Vec<Verifier>> {
        let verifiers = if let Some(series) = series_filter {
            sqlx::query_as::<_, Verifier>(
                "SELECT * FROM verifiers WHERE series = ? ORDER BY transaction_date DESC, number DESC",
            )
            .bind(series)
            .fetch_all(self.pool)
            .await?
        } else {
            sqlx::query_as::<_, Verifier>(
                "SELECT * FROM verifiers ORDER BY transaction_date DESC, series, number DESC",
            )
            .fetch_all(self.pool)
            .await?
        };

        Ok(verifiers)
    }

    /// Rich list of verifiers with total debit amounts, counts, and receipt metadata
    pub async fn list_with_summary(
        &self,
        filter: VerifierListFilter,
    ) -> CoreResult<Vec<VerifierSummary>> {
        let mut verifiers = if let Some(fy_id) = filter.fiscal_year_id {
            sqlx::query_as::<_, Verifier>(
                "SELECT * FROM verifiers WHERE fiscal_year_id = ? ORDER BY transaction_date DESC, series, number DESC",
            )
            .bind(fy_id)
            .fetch_all(self.pool)
            .await?
        } else {
            sqlx::query_as::<_, Verifier>(
                "SELECT * FROM verifiers ORDER BY transaction_date DESC, series, number DESC",
            )
            .fetch_all(self.pool)
            .await?
        };

        if let Some(series) = &filter.series {
            if !series.is_empty() {
                verifiers.retain(|v| v.series == *series);
            }
        }
        if let Some(from) = &filter.from_date {
            if !from.is_empty() {
                verifiers.retain(|v| v.transaction_date.format("%Y-%m-%d").to_string() >= *from);
            }
        }
        if let Some(to) = &filter.to_date {
            if !to.is_empty() {
                verifiers.retain(|v| v.transaction_date.format("%Y-%m-%d").to_string() <= *to);
            }
        }
        if let Some(q) = &filter.search {
            let ql = q.trim().to_lowercase();
            if !ql.is_empty() {
                verifiers.retain(|v| {
                    v.description.to_lowercase().contains(&ql)
                        || format!("{}{}", v.series, v.number).to_lowercase().contains(&ql)
                        || v.external_reference
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&ql)
                });
            }
        }

        // Load transaction sums per verifier in one query
        let tx_rows: Vec<(i64, String)> =
            sqlx::query_as("SELECT verifier_id, amount FROM transactions")
                .fetch_all(self.pool)
                .await?;

        let mut debit_by_ver: HashMap<i64, i64> = HashMap::new();
        let mut net_by_ver: HashMap<i64, i64> = HashMap::new();
        let mut count_by_ver: HashMap<i64, i64> = HashMap::new();
        for (vid, amt) in tx_rows {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            if ore > 0 {
                *debit_by_ver.entry(vid).or_insert(0) += ore;
            }
            *net_by_ver.entry(vid).or_insert(0) += ore;
            *count_by_ver.entry(vid).or_insert(0) += 1;
        }

        // Load attachment counts per verifier in one query
        let att_rows: Vec<(i64, i64)> =
            sqlx::query_as("SELECT verifier_id, COUNT(*) FROM attachments GROUP BY verifier_id")
                .fetch_all(self.pool)
                .await?;
        let att_map: HashMap<i64, i64> = att_rows.into_iter().collect();

        let summaries = verifiers
            .into_iter()
            .map(|v| {
                let vid = v.id;
                let total_debit = debit_by_ver.get(&vid).copied().unwrap_or(0);
                let net = net_by_ver.get(&vid).copied().unwrap_or(0);
                let tx_count = count_by_ver.get(&vid).copied().unwrap_or(0);
                let att_count = att_map.get(&vid).copied().unwrap_or(0);
                VerifierSummary {
                    verifier: v,
                    total_amount: ore_to_f64(total_debit),
                    transaction_count: tx_count,
                    attachment_count: att_count,
                    balanced: net == 0,
                }
            })
            .collect();

        Ok(summaries)
    }

    /// Return a map of paperless_doc_id -> (verifier_id, series, number)
    pub async fn list_booked_paperless_docs(&self) -> CoreResult<HashMap<i64, (i64, String, i32)>> {
        let rows: Vec<(i64, i64, String, i32)> = sqlx::query_as(
            "SELECT paperless_doc_id, id, series, number FROM verifiers WHERE paperless_doc_id IS NOT NULL",
        )
        .fetch_all(self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|(doc_id, vid, series, num)| (doc_id, (vid, series, num)))
            .collect())
    }

    pub async fn update(&self, id: i64, update: UpdateVerifier) -> CoreResult<Verifier> {
        let existing = self.get_by_id(id).await?;
        let now = Utc::now();

        let changing_accounting = update.series.is_some()
            || update.number.is_some()
            || update.transaction_date.is_some()
            || update.description.is_some();

        if existing.is_locked && changing_accounting {
            return Err(CoreError::Validation(
                "Låsta verifikat kan inte ändras — skapa ett rättelseverifikat (storno) istället"
                    .to_string(),
            ));
        }

        let series = update.series.unwrap_or(existing.series);
        let number = update.number.unwrap_or(existing.number);
        let transaction_date = update.transaction_date.unwrap_or(existing.transaction_date);
        let description = update.description.unwrap_or(existing.description);
        let external_reference = update.external_reference.or(existing.external_reference);
        let is_locked = update.is_locked.unwrap_or(existing.is_locked);
        let paperless_doc_id = update.paperless_doc_id.unwrap_or(existing.paperless_doc_id);
        let paperless_doc_title = update
            .paperless_doc_title
            .unwrap_or(existing.paperless_doc_title);

        let result = sqlx::query_as::<_, Verifier>(
            r#"
            UPDATE verifiers
            SET series = ?, number = ?, transaction_date = ?,
                description = ?, external_reference = ?, is_locked = ?,
                paperless_doc_id = ?, paperless_doc_title = ?,
                updated_at = ?
            WHERE id = ?
            RETURNING *
            "#,
        )
        .bind(&series)
        .bind(number)
        .bind(transaction_date.format("%Y-%m-%d").to_string())
        .bind(&description)
        .bind(&external_reference)
        .bind(is_locked)
        .bind(paperless_doc_id)
        .bind(&paperless_doc_title)
        .bind(now.to_rfc3339())
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        Ok(result)
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        let existing = self.get_by_id(id).await?;
        if existing.is_locked {
            return Err(CoreError::Validation(
                "Låsta verifikat får inte raderas — skapa ett rättelseverifikat istället"
                    .to_string(),
            ));
        }
        sqlx::query("DELETE FROM verifiers WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_next_number(
        &self,
        series: &str,
        fiscal_year_id: Option<i64>,
    ) -> CoreResult<i32> {
        let result: Option<(Option<i32>,)> = if let Some(fy_id) = fiscal_year_id {
            sqlx::query_as(
                "SELECT MAX(number) FROM verifiers WHERE series = ? AND fiscal_year_id = ?",
            )
            .bind(series)
            .bind(fy_id)
            .fetch_optional(self.pool)
            .await?
        } else {
            sqlx::query_as("SELECT MAX(number) FROM verifiers WHERE series = ?")
                .bind(series)
                .fetch_optional(self.pool)
                .await?
        };

        Ok(result.and_then(|(n,)| n).unwrap_or(0) + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{initialize_database, AccountRepository, FiscalYearRepository};
    use crate::models::{NewFiscalYear, NewVerifierLine};
    use chrono::NaiveDate;

    #[tokio::test]
    async fn test_atomic_verifier_and_storno() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let fy_repo = FiscalYearRepository::new(&pool);
        let acc_repo = AccountRepository::new(&pool);
        let ver_repo = VerifierRepository::new(&pool);

        let fy = fy_repo
            .create(NewFiscalYear {
                start_date: "2026-01-01".to_string(),
                end_date: "2026-12-31".to_string(),
                description: "2026".to_string(),
                is_active: true,
            })
            .await
            .unwrap();

        let bank = acc_repo.get_by_number(1930).await.unwrap();
        let rent = acc_repo.get_by_number(5010).await.unwrap();

        // Unbalanced must fail
        let unbalanced = ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
                description: "Bad".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine {
                        account_id: rent.id,
                        amount: "100.00".to_string(),
                        description: None,
                    },
                    NewVerifierLine {
                        account_id: bank.id,
                        amount: "-99.00".to_string(),
                        description: None,
                    },
                ],
            })
            .await;
        assert!(unbalanced.is_err());

        // Balanced succeeds
        let (ver, txs) = ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
                description: "Lokalhyra mars".to_string(),
                external_reference: Some("F-100".to_string()),
                fiscal_year_id: Some(fy.id),
                paperless_doc_id: Some(42),
                paperless_doc_title: Some("Hyresavi mars.pdf".to_string()),
                transactions: vec![
                    NewVerifierLine {
                        account_id: rent.id,
                        amount: "5000.00".to_string(),
                        description: None,
                    },
                    NewVerifierLine {
                        account_id: bank.id,
                        amount: "-5000.00".to_string(),
                        description: None,
                    },
                ],
            })
            .await
            .unwrap();
        assert_eq!(ver.number, 1);
        assert_eq!(txs.len(), 2);
        assert_eq!(ver.paperless_doc_id, Some(42));

        // Storno creates A2 and locks A1
        let (rev, rev_txs) = ver_repo
            .reverse_verifier(ver.id, Some("Fel belopp".to_string()))
            .await
            .unwrap();
        assert_eq!(rev.number, 2);
        assert_eq!(rev_txs.len(), 2);
        let reloaded = ver_repo.get_by_id(ver.id).await.unwrap();
        assert!(reloaded.is_locked);
        assert_eq!(reloaded.corrected_by_id, Some(rev.id));
    }
}
