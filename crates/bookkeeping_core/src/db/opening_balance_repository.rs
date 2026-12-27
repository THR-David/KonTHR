use crate::models::{OpeningBalance, OpeningBalanceWithAccount, UpsertOpeningBalance};
use crate::money::{format_ore_to_sek, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use sqlx::SqlitePool;

pub struct OpeningBalanceRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> OpeningBalanceRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn list_by_fiscal_year(
        &self,
        fiscal_year_id: i64,
    ) -> CoreResult<Vec<OpeningBalanceWithAccount>> {
        let rows = sqlx::query_as::<_, OpeningBalanceWithAccount>(
            r#"
            SELECT
                ob.id,
                ob.fiscal_year_id,
                ob.account_id,
                a.account_number,
                a.name as account_name,
                ob.amount
            FROM opening_balances ob
            JOIN accounts a ON a.id = ob.account_id
            WHERE ob.fiscal_year_id = ?
            ORDER BY a.account_number
            "#,
        )
        .bind(fiscal_year_id)
        .fetch_all(self.pool)
        .await?;

        Ok(rows)
    }

    pub async fn upsert(&self, item: UpsertOpeningBalance) -> CoreResult<OpeningBalance> {
        let ore = parse_sek_to_ore(&item.amount).map_err(CoreError::Validation)?;
        let normalized = format_ore_to_sek(ore);

        let result = sqlx::query_as::<_, OpeningBalance>(
            r#"
            INSERT INTO opening_balances (fiscal_year_id, account_id, amount)
            VALUES (?, ?, ?)
            ON CONFLICT(fiscal_year_id, account_id)
            DO UPDATE SET amount = excluded.amount, updated_at = datetime('now')
            RETURNING *
            "#,
        )
        .bind(item.fiscal_year_id)
        .bind(item.account_id)
        .bind(&normalized)
        .fetch_one(self.pool)
        .await?;

        Ok(result)
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        sqlx::query("DELETE FROM opening_balances WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }
}
