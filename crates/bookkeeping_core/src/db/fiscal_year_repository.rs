use crate::db::{AccountRepository, OpeningBalanceRepository, VerifierRepository};
use crate::models::{
    CreateVerifierWithTransactions, FiscalYear, NewFiscalYear, NewVerifierLine, UpdateFiscalYear,
    UpsertOpeningBalance, Verifier,
};
use crate::money::{format_ore_to_sek, ore_to_f64, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosingAccountItem {
    pub account_number: i32,
    pub account_name: String,
    pub balance: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiscalYearClosingStatus {
    pub fiscal_year: FiscalYear,
    pub verifier_count: i64,
    pub unbalanced_verifiers: i64,
    pub open_vat_accounts: Vec<ClosingAccountItem>,
    pub unbooked_mileage_count: i64,
    pub fixed_assets: Vec<ClosingAccountItem>,
    pub net_income: f64,
    pub booked_8999: f64,
    pub result_already_booked: bool,
    pub equity_sub_accounts: Vec<ClosingAccountItem>,
}

pub struct FiscalYearRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> FiscalYearRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, new_fiscal_year: NewFiscalYear) -> CoreResult<FiscalYear> {
        new_fiscal_year.validate().map_err(CoreError::Validation)?;

        if new_fiscal_year.is_active {
            self.deactivate_all().await?;
        }

        let result = sqlx::query_as::<_, FiscalYear>(
            r#"
            INSERT INTO fiscal_years (start_date, end_date, description, is_active, is_closed)
            VALUES (?, ?, ?, ?, 0)
            RETURNING *
            "#,
        )
        .bind(&new_fiscal_year.start_date)
        .bind(&new_fiscal_year.end_date)
        .bind(&new_fiscal_year.description)
        .bind(new_fiscal_year.is_active)
        .fetch_one(self.pool)
        .await?;

        Ok(result)
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<FiscalYear> {
        let fiscal_year =
            sqlx::query_as::<_, FiscalYear>("SELECT * FROM fiscal_years WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool)
                .await?
                .ok_or_else(|| {
                    CoreError::NotFound(format!("Räkenskapsår med id {} hittades inte", id))
                })?;

        Ok(fiscal_year)
    }

    pub async fn get_active(&self) -> CoreResult<Option<FiscalYear>> {
        let fiscal_year = sqlx::query_as::<_, FiscalYear>(
            "SELECT * FROM fiscal_years WHERE is_active = 1 LIMIT 1",
        )
        .fetch_optional(self.pool)
        .await?;

        Ok(fiscal_year)
    }

    pub async fn find_by_date(&self, date: &str) -> CoreResult<Option<FiscalYear>> {
        let fiscal_year = sqlx::query_as::<_, FiscalYear>(
            "SELECT * FROM fiscal_years WHERE start_date <= ? AND end_date >= ? LIMIT 1",
        )
        .bind(date)
        .bind(date)
        .fetch_optional(self.pool)
        .await?;

        Ok(fiscal_year)
    }

    pub async fn find_by_dates(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> CoreResult<Option<FiscalYear>> {
        let fy = sqlx::query_as::<_, FiscalYear>(
            "SELECT * FROM fiscal_years WHERE start_date = ? AND end_date = ? LIMIT 1",
        )
        .bind(start_date)
        .bind(end_date)
        .fetch_optional(self.pool)
        .await?;

        Ok(fy)
    }

    pub async fn list(&self) -> CoreResult<Vec<FiscalYear>> {
        let fiscal_years = sqlx::query_as::<_, FiscalYear>(
            "SELECT * FROM fiscal_years ORDER BY start_date DESC",
        )
        .fetch_all(self.pool)
        .await?;

        Ok(fiscal_years)
    }

    pub async fn set_active(&self, id: i64) -> CoreResult<FiscalYear> {
        self.deactivate_all().await?;

        let fiscal_year = sqlx::query_as::<_, FiscalYear>(
            "UPDATE fiscal_years SET is_active = 1, updated_at = datetime('now') WHERE id = ? RETURNING *",
        )
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        Ok(fiscal_year)
    }

    async fn deactivate_all(&self) -> CoreResult<()> {
        sqlx::query("UPDATE fiscal_years SET is_active = 0, updated_at = datetime('now')")
            .execute(self.pool)
            .await?;
        Ok(())
    }

    pub async fn update(&self, id: i64, update: UpdateFiscalYear) -> CoreResult<FiscalYear> {
        let fiscal_year = self.get_by_id(id).await?;

        let start_date = update.start_date.unwrap_or(fiscal_year.start_date);
        let end_date = update.end_date.unwrap_or(fiscal_year.end_date);
        let description = update.description.unwrap_or(fiscal_year.description);

        if let Some(true) = update.is_active {
            self.deactivate_all().await?;
        }

        let is_active = update.is_active.unwrap_or(fiscal_year.is_active);
        let is_closed = update.is_closed.unwrap_or(fiscal_year.is_closed);

        // Lock all verifiers in this year if closing the fiscal year
        if is_closed && !fiscal_year.is_closed {
            sqlx::query("UPDATE verifiers SET is_locked = 1, updated_at = datetime('now') WHERE fiscal_year_id = ?")
                .bind(id)
                .execute(self.pool)
                .await?;
        }

        let updated = sqlx::query_as::<_, FiscalYear>(
            "UPDATE fiscal_years SET start_date = ?, end_date = ?, description = ?, is_active = ?, is_closed = ?, updated_at = datetime('now') WHERE id = ? RETURNING *",
        )
        .bind(&start_date)
        .bind(&end_date)
        .bind(&description)
        .bind(is_active)
        .bind(is_closed)
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        Ok(updated)
    }

    /// Carry forward closing balance sheet balances (accounts 1000-2999 + net income into 2010)
    /// from `from_fy_id` as opening balances (#IB) into `to_fy_id`.
    pub async fn carry_forward_balances(&self, from_fy_id: i64, to_fy_id: i64) -> CoreResult<usize> {
        if from_fy_id == to_fy_id {
            return Err(CoreError::Validation(
                "Kan inte överföra ingående balanser till samma räkenskapsår".to_string(),
            ));
        }

        let _from_fy = self.get_by_id(from_fy_id).await?;
        let to_fy = self.get_by_id(to_fy_id).await?;
        if to_fy.is_closed {
            return Err(CoreError::Validation(
                "Målräkenskapsåret är stängt".to_string(),
            ));
        }

        // Accumulate opening balances + period transactions in exact ören
        let mut balances: HashMap<(i64, i32), i64> = HashMap::new();

        let obs: Vec<(i64, i32, String)> = sqlx::query_as(
            r#"
            SELECT ob.account_id, a.account_number, ob.amount
            FROM opening_balances ob
            JOIN accounts a ON a.id = ob.account_id
            WHERE ob.fiscal_year_id = ?
            "#,
        )
        .bind(from_fy_id)
        .fetch_all(self.pool)
        .await?;

        for (acc_id, acc_num, amt) in obs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            *balances.entry((acc_id, acc_num)).or_insert(0) += ore;
        }

        let txs: Vec<(i64, i32, String)> = sqlx::query_as(
            r#"
            SELECT t.account_id, a.account_number, t.amount
            FROM transactions t
            JOIN verifiers v ON v.id = t.verifier_id
            JOIN accounts a ON a.id = t.account_id
            WHERE v.fiscal_year_id = ?
            "#,
        )
        .bind(from_fy_id)
        .fetch_all(self.pool)
        .await?;

        for (acc_id, acc_num, amt) in txs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            *balances.entry((acc_id, acc_num)).or_insert(0) += ore;
        }

        // Sum income statement (3000-8999) net into 2010 (Eget kapital) for enskild firma
        // Note: in double-entry, profit is negative sum on 3000-8999 (credit > debit), which matches equity credit sign!
        let mut pl_sum_ore: i64 = 0;
        let ob_repo = OpeningBalanceRepository::new(self.pool);
        let acc_repo = AccountRepository::new(self.pool);
        let mut bs_entries: HashMap<i64, i64> = HashMap::new();

        for ((acc_id, acc_num), ore) in balances {
            if (1000..=2999).contains(&acc_num) {
                if ore != 0 {
                    *bs_entries.entry(acc_id).or_insert(0) += ore;
                }
            } else if (3000..=8999).contains(&acc_num) {
                pl_sum_ore += ore;
            }
        }

        if pl_sum_ore != 0 {
            let equity_account = acc_repo
                .get_or_create(2019, "Årets resultat, delägare 1")
                .await?;
            *bs_entries.entry(equity_account.id).or_insert(0) += pl_sum_ore;
        }

        let mut count = 0;
        for (account_id, ore) in bs_entries {
            if ore != 0 {
                ob_repo
                    .upsert(UpsertOpeningBalance {
                        fiscal_year_id: to_fy_id,
                        account_id,
                        amount: format_ore_to_sek(ore),
                    })
                    .await?;
                count += 1;
            }
        }

        Ok(count)
    }

    /// Compute full Swedish Enskild Firma year-end closing checklist & status
    pub async fn closing_status(&self, fy_id: i64) -> CoreResult<FiscalYearClosingStatus> {
        let fy = self.get_by_id(fy_id).await?;

        let (verifier_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM verifiers WHERE fiscal_year_id = ?")
                .bind(fy_id)
                .fetch_one(self.pool)
                .await?;

        // Check if any verifiers in this year are unbalanced
        let tx_by_ver: Vec<(i64, String)> = sqlx::query_as(
            "SELECT t.verifier_id, t.amount FROM transactions t JOIN verifiers v ON v.id = t.verifier_id WHERE v.fiscal_year_id = ?",
        )
        .bind(fy_id)
        .fetch_all(self.pool)
        .await?;
        let mut ver_sums: HashMap<i64, i64> = HashMap::new();
        for (vid, amt) in tx_by_ver {
            *ver_sums.entry(vid).or_insert(0) += parse_sek_to_ore(&amt).unwrap_or(0);
        }
        let unbalanced_verifiers = ver_sums.values().filter(|&&s| s != 0).count() as i64;

        let (unbooked_mileage_count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM mileage_trips WHERE (fiscal_year_id = ? OR fiscal_year_id IS NULL) AND verifier_id IS NULL",
        )
        .bind(fy_id)
        .fetch_one(self.pool)
        .await
        .unwrap_or((0,));

        // Accumulate IB + period transactions per account
        let mut by_acc: HashMap<i32, (String, i64)> = HashMap::new();
        let obs: Vec<(i32, String, String)> = sqlx::query_as(
            "SELECT a.account_number, a.name, ob.amount FROM opening_balances ob JOIN accounts a ON a.id = ob.account_id WHERE ob.fiscal_year_id = ?",
        )
        .bind(fy_id)
        .fetch_all(self.pool)
        .await?;
        for (num, name, amt) in obs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            by_acc
                .entry(num)
                .and_modify(|(_, s)| *s += ore)
                .or_insert((name, ore));
        }

        let txs: Vec<(i32, String, String)> = sqlx::query_as(
            "SELECT a.account_number, a.name, t.amount FROM transactions t JOIN verifiers v ON v.id = t.verifier_id JOIN accounts a ON a.id = t.account_id WHERE v.fiscal_year_id = ?",
        )
        .bind(fy_id)
        .fetch_all(self.pool)
        .await?;

        // Track period-only P&L (3000-8998) and 8999 separately
        let mut pl_pre_8999_ore: i64 = 0;
        let mut acc_8999_ore: i64 = 0;
        for (num, name, amt) in txs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            by_acc
                .entry(num)
                .and_modify(|(_, s)| *s += ore)
                .or_insert((name, ore));
            if (3000..=8998).contains(&num) {
                pl_pre_8999_ore += ore;
            } else if num == 8999 {
                acc_8999_ore += ore;
            }
        }

        let mut open_vat_accounts = Vec::new();
        let mut fixed_assets = Vec::new();
        let mut equity_sub_accounts = Vec::new();

        for (num, (name, ore)) in by_acc {
            if ore == 0 {
                continue;
            }
            if (2610..=2649).contains(&num) {
                open_vat_accounts.push(ClosingAccountItem {
                    account_number: num,
                    account_name: name,
                    balance: ore_to_f64(ore),
                });
            } else if (1100..=1299).contains(&num) {
                fixed_assets.push(ClosingAccountItem {
                    account_number: num,
                    account_name: name,
                    balance: ore_to_f64(ore),
                });
            } else if matches!(num, 2011 | 2012 | 2013 | 2017 | 2018 | 2019) {
                equity_sub_accounts.push(ClosingAccountItem {
                    account_number: num,
                    account_name: name,
                    balance: ore_to_f64(ore),
                });
            }
        }

        open_vat_accounts.sort_by_key(|a| a.account_number);
        fixed_assets.sort_by_key(|a| a.account_number);
        equity_sub_accounts.sort_by_key(|a| a.account_number);

        // Profit is -pl_pre_8999_ore; already booked when 3000..=8999 sums to 0
        let net_income_ore = -pl_pre_8999_ore;
        let result_already_booked = (pl_pre_8999_ore + acc_8999_ore) == 0;

        Ok(FiscalYearClosingStatus {
            fiscal_year: fy,
            verifier_count,
            unbalanced_verifiers,
            open_vat_accounts,
            unbooked_mileage_count,
            fixed_assets,
            net_income: ore_to_f64(net_income_ore),
            booked_8999: ore_to_f64(acc_8999_ore),
            result_already_booked,
            equity_sub_accounts,
        })
    }

    /// Book year-end result (Årets resultat): 8999 <-> 2019 on the fiscal year's end_date.
    pub async fn book_year_end_result(&self, fy_id: i64) -> CoreResult<Verifier> {
        let fy = self.get_by_id(fy_id).await?;
        if fy.is_closed {
            return Err(CoreError::Validation(
                "Räkenskapsåret är redan stängt".to_string(),
            ));
        }

        let txs: Vec<(i32, String)> = sqlx::query_as(
            "SELECT a.account_number, t.amount FROM transactions t JOIN verifiers v ON v.id = t.verifier_id JOIN accounts a ON a.id = t.account_id WHERE v.fiscal_year_id = ? AND a.account_number BETWEEN 3000 AND 8999",
        )
        .bind(fy_id)
        .fetch_all(self.pool)
        .await?;

        let unclosed_pl_ore: i64 = txs
            .iter()
            .map(|(_, amt)| parse_sek_to_ore(amt).unwrap_or(0))
            .sum();

        if unclosed_pl_ore == 0 {
            return Err(CoreError::Validation(
                "Årets resultat är redan bokfört (eller 0,00 kr)".to_string(),
            ));
        }

        // Profit => unclosed_pl_ore < 0 => Debit 8999 (+profit), Credit 2019 (-profit)
        // Loss   => unclosed_pl_ore > 0 => Debit 2019 (+loss),   Credit 8999 (-loss)
        let profit_ore = -unclosed_pl_ore;

        let acc_repo = AccountRepository::new(self.pool);
        let acc_8999 = acc_repo.get_or_create(8999, "Årets resultat").await?;
        let acc_2019 = acc_repo
            .get_or_create(2019, "Årets resultat, delägare 1")
            .await?;

        let end_date = NaiveDate::parse_from_str(&fy.end_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt slutdatum på räkenskapsår".to_string()))?;

        let (ver, _) = VerifierRepository::new(self.pool)
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: end_date,
                description: format!("Bokslut — omföring av årets resultat ({})", fy.description),
                external_reference: Some("Bokslut".to_string()),
                fiscal_year_id: Some(fy_id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine {
                        account_id: acc_8999.id,
                        amount: format_ore_to_sek(profit_ore),
                        description: Some("Årets resultat (bokslut)".to_string()),
                    },
                    NewVerifierLine {
                        account_id: acc_2019.id,
                        amount: format_ore_to_sek(-profit_ore),
                        description: Some("Årets resultat till eget kapital".to_string()),
                    },
                ],
            })
            .await?;

        Ok(ver)
    }

    /// Start-of-year equity rollover (Enskild Firma):
    /// Zeroes out 2011, 2012, 2013, 2017, 2018, 2019 into 2010 (Eget kapital) on `start_date` (e.g. Jan 1).
    pub async fn rollover_new_year_equity(&self, fy_id: i64) -> CoreResult<Verifier> {
        let fy = self.get_by_id(fy_id).await?;
        if fy.is_closed {
            return Err(CoreError::Validation(
                "Kan inte skapa omföring i ett stängt räkenskapsår".to_string(),
            ));
        }

        // Compute current balance (IB + transactions) on 2011, 2012, 2013, 2017, 2018, 2019
        let mut sub_balances: HashMap<i32, (i64, String, i64)> = HashMap::new();

        let obs: Vec<(i64, i32, String, String)> = sqlx::query_as(
            "SELECT a.id, a.account_number, a.name, ob.amount FROM opening_balances ob JOIN accounts a ON a.id = ob.account_id WHERE ob.fiscal_year_id = ? AND a.account_number IN (2011, 2012, 2013, 2017, 2018, 2019)",
        )
        .bind(fy_id)
        .fetch_all(self.pool)
        .await?;
        for (aid, num, name, amt) in obs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            sub_balances
                .entry(num)
                .and_modify(|(_, _, s)| *s += ore)
                .or_insert((aid, name, ore));
        }

        let txs: Vec<(i64, i32, String, String)> = sqlx::query_as(
            "SELECT a.id, a.account_number, a.name, t.amount FROM transactions t JOIN verifiers v ON v.id = t.verifier_id JOIN accounts a ON a.id = t.account_id WHERE v.fiscal_year_id = ? AND a.account_number IN (2011, 2012, 2013, 2017, 2018, 2019)",
        )
        .bind(fy_id)
        .fetch_all(self.pool)
        .await?;
        for (aid, num, name, amt) in txs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            sub_balances
                .entry(num)
                .and_modify(|(_, _, s)| *s += ore)
                .or_insert((aid, name, ore));
        }

        let mut sorted: Vec<(i32, i64, String, i64)> = sub_balances
            .into_iter()
            .filter(|(_, (_, _, ore))| *ore != 0)
            .map(|(num, (aid, name, ore))| (num, aid, name, ore))
            .collect();
        sorted.sort_by_key(|(num, _, _, _)| *num);

        if sorted.is_empty() {
            return Err(CoreError::Validation(
                "Konton 2011–2019 är redan nollställda i detta räkenskapsår".to_string(),
            ));
        }

        let mut lines = Vec::new();
        let mut net_to_2010_ore: i64 = 0;

        for (num, aid, name, bal_ore) in sorted {
            // Reverse each sub-account to zero it out
            let rev = -bal_ore;
            net_to_2010_ore += bal_ore; // Original balance moves into 2010
            lines.push(NewVerifierLine {
                account_id: aid,
                amount: format_ore_to_sek(rev),
                description: Some(format!("Nollställning {} {}", num, name)),
            });
        }

        if net_to_2010_ore != 0 {
            let acc_2010 = AccountRepository::new(self.pool)
                .get_or_create(2010, "Eget kapital")
                .await?;
            lines.push(NewVerifierLine {
                account_id: acc_2010.id,
                amount: format_ore_to_sek(net_to_2010_ore),
                description: Some("Omföring till eget kapital (2010)".to_string()),
            });
        }

        let start_date = NaiveDate::parse_from_str(&fy.start_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt startdatum på räkenskapsår".to_string()))?;

        let (ver, _) = VerifierRepository::new(self.pool)
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: start_date,
                description: format!("Omföring eget kapital vid årets början ({})", fy.description),
                external_reference: Some("Nyårsomföring".to_string()),
                fiscal_year_id: Some(fy_id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: lines,
            })
            .await?;

        Ok(ver)
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        let result = sqlx::query("DELETE FROM fiscal_years WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!(
                "Räkenskapsår med id {} hittades inte",
                id
            )));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::initialize_database;

    #[tokio::test]
    async fn test_fiscal_year_crud() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let repo = FiscalYearRepository::new(&pool);

        let created = repo
            .create(NewFiscalYear {
                start_date: "2024-01-01".to_string(),
                end_date: "2024-12-31".to_string(),
                description: "Räkenskapsår 2024".to_string(),
                is_active: true,
            })
            .await
            .unwrap();
        assert!(created.is_active);
        assert!(!created.is_closed);

        let created2 = repo
            .create(NewFiscalYear {
                start_date: "2025-01-01".to_string(),
                end_date: "2025-12-31".to_string(),
                description: "Räkenskapsår 2025".to_string(),
                is_active: true,
            })
            .await
            .unwrap();
        assert!(created2.is_active);
        assert!(!repo.get_by_id(created.id).await.unwrap().is_active);

        repo.delete(created.id).await.unwrap();
        assert_eq!(repo.list().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn test_year_end_closing_and_new_year_equity_rollover() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let fy_repo = FiscalYearRepository::new(&pool);
        let acc_repo = AccountRepository::new(&pool);
        let ver_repo = VerifierRepository::new(&pool);

        let fy2025 = fy_repo
            .create(NewFiscalYear {
                start_date: "2025-01-01".to_string(),
                end_date: "2025-12-31".to_string(),
                description: "Räkenskapsår 2025".to_string(),
                is_active: true,
            })
            .await
            .unwrap();

        let fy2026 = fy_repo
            .create(NewFiscalYear {
                start_date: "2026-01-01".to_string(),
                end_date: "2026-12-31".to_string(),
                description: "Räkenskapsår 2026".to_string(),
                is_active: false,
            })
            .await
            .unwrap();

        let acc_1930 = acc_repo.get_or_create(1930, "Företagskonto").await.unwrap();
        let acc_3010 = acc_repo.get_or_create(3010, "Försäljning").await.unwrap();
        let acc_2013 = acc_repo.get_or_create(2013, "Eget uttag").await.unwrap();
        let acc_2018 = acc_repo.get_or_create(2018, "Egen insättning").await.unwrap();

        // Book 10,000 kr revenue
        ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                description: "Konsultintäkt".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy2025.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine {
                        account_id: acc_1930.id,
                        amount: "10000.00".to_string(),
                        description: None,
                    },
                    NewVerifierLine {
                        account_id: acc_3010.id,
                        amount: "-10000.00".to_string(),
                        description: None,
                    },
                ],
            })
            .await
            .unwrap();

        // Book 3,000 kr owner withdrawal (2013) & 1,000 kr deposit (2018)
        ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2025, 9, 1).unwrap(),
                description: "Eget uttag".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy2025.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine {
                        account_id: acc_2013.id,
                        amount: "3000.00".to_string(),
                        description: None,
                    },
                    NewVerifierLine {
                        account_id: acc_1930.id,
                        amount: "-3000.00".to_string(),
                        description: None,
                    },
                ],
            })
            .await
            .unwrap();

        ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2025, 10, 1).unwrap(),
                description: "Egen insättning".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy2025.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine {
                        account_id: acc_1930.id,
                        amount: "1000.00".to_string(),
                        description: None,
                    },
                    NewVerifierLine {
                        account_id: acc_2018.id,
                        amount: "-1000.00".to_string(),
                        description: None,
                    },
                ],
            })
            .await
            .unwrap();

        // 1. Check status before closing
        let status_before = fy_repo.closing_status(fy2025.id).await.unwrap();
        assert_eq!(status_before.unbalanced_verifiers, 0);
        assert!(!status_before.result_already_booked);
        assert!((status_before.net_income - 10000.0).abs() < 0.01);

        // 2. Book year-end result (8999 <-> 2019)
        let res_ver = fy_repo.book_year_end_result(fy2025.id).await.unwrap();
        assert_eq!(
            res_ver.transaction_date,
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap()
        );

        let status_after = fy_repo.closing_status(fy2025.id).await.unwrap();
        assert!(status_after.result_already_booked);
        assert!((status_after.net_income - 10000.0).abs() < 0.01);
        assert!(fy_repo.book_year_end_result(fy2025.id).await.is_err());

        // 3. Carry forward closing balances into 2026
        let carried = fy_repo
            .carry_forward_balances(fy2025.id, fy2026.id)
            .await
            .unwrap();
        assert!(carried >= 4); // 1930, 2013, 2018, 2019

        // 4. Verify 2026 has non-zero equity sub-accounts (2013, 2018, 2019), then roll over to 2010 on 2026-01-01
        let status_2026_before = fy_repo.closing_status(fy2026.id).await.unwrap();
        assert_eq!(status_2026_before.equity_sub_accounts.len(), 3);

        let roll_ver = fy_repo.rollover_new_year_equity(fy2026.id).await.unwrap();
        assert_eq!(
            roll_ver.transaction_date,
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()
        );

        let status_2026_after = fy_repo.closing_status(fy2026.id).await.unwrap();
        assert!(status_2026_after.equity_sub_accounts.is_empty());

        // Verify 2010 now holds net equity: -10000 (profit) - 1000 (deposit) + 3000 (withdrawal) = -8000 credit
        let balances_2026 = crate::db::ReportRepository::new(&pool)
            .account_balances(Some(fy2026.id))
            .await
            .unwrap();
        let acc_2010 = acc_repo.get_by_number(2010).await.unwrap();
        let bal_2010 = balances_2026.get(&acc_2010.id).copied().unwrap_or(0.0);
        assert!((bal_2010 - (-8000.0)).abs() < 0.01);
    }
}
