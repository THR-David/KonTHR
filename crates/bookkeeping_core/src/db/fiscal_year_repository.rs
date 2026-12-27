use crate::db::{AccountRepository, OpeningBalanceRepository};
use crate::models::{FiscalYear, NewFiscalYear, UpdateFiscalYear, UpsertOpeningBalance};
use crate::money::{format_ore_to_sek, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use sqlx::SqlitePool;
use std::collections::HashMap;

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
            let equity_account = acc_repo.get_or_create(2010, "Eget kapital").await?;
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
}
