use crate::models::{Account, AccountType, NewAccount, UpdateAccount};
use crate::{CoreError, CoreResult};
use sqlx::SqlitePool;

pub struct AccountRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> AccountRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, new_account: NewAccount) -> CoreResult<Account> {
        if !(1000..=9999).contains(&new_account.account_number) {
            return Err(CoreError::Validation(
                "Kontonummer måste vara mellan 1000 och 9999".to_string(),
            ));
        }

        let account_type = new_account
            .account_type
            .unwrap_or_else(|| AccountType::from_account_number(new_account.account_number));
        let account_type_str = account_type.to_string();

        let result = sqlx::query_as::<_, Account>(
            r#"
            INSERT INTO accounts (account_number, name, account_type, description, active)
            VALUES (?, ?, ?, ?, 1)
            RETURNING *
            "#,
        )
        .bind(new_account.account_number)
        .bind(new_account.name.trim())
        .bind(&account_type_str)
        .bind(&new_account.description)
        .fetch_one(self.pool)
        .await?;

        Ok(result)
    }

    /// Create account if it doesn't exist, otherwise return existing account (and optionally update name if blank).
    pub async fn get_or_create(&self, account_number: i32, name: &str) -> CoreResult<Account> {
        if let Ok(existing) = self.get_by_number(account_number).await {
            return Ok(existing);
        }
        let acc_type = AccountType::from_account_number(account_number);
        self.create(NewAccount {
            account_number,
            name: if name.trim().is_empty() {
                format!("Konto {}", account_number)
            } else {
                name.trim().to_string()
            },
            account_type: Some(acc_type),
            description: None,
        })
        .await
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<Account> {
        let account = sqlx::query_as::<_, Account>("SELECT * FROM accounts WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Konto med id {} hittades inte", id)))?;

        Ok(account)
    }

    pub async fn get_by_number(&self, account_number: i32) -> CoreResult<Account> {
        let account =
            sqlx::query_as::<_, Account>("SELECT * FROM accounts WHERE account_number = ?")
                .bind(account_number)
                .fetch_optional(self.pool)
                .await?
                .ok_or_else(|| {
                    CoreError::NotFound(format!("Konto {} hittades inte", account_number))
                })?;

        Ok(account)
    }

    pub async fn list(
        &self,
        account_type: Option<&AccountType>,
        active_only: bool,
    ) -> CoreResult<Vec<Account>> {
        let accounts = if let Some(acc_type) = account_type {
            let type_str = acc_type.to_string();
            sqlx::query_as::<_, Account>(
                "SELECT * FROM accounts WHERE account_type = ? AND (? = 0 OR active = 1) ORDER BY account_number",
            )
            .bind(&type_str)
            .bind(active_only as i32)
            .fetch_all(self.pool)
            .await?
        } else {
            sqlx::query_as::<_, Account>(
                "SELECT * FROM accounts WHERE (? = 0 OR active = 1) ORDER BY account_number",
            )
            .bind(active_only as i32)
            .fetch_all(self.pool)
            .await?
        };

        Ok(accounts)
    }

    pub async fn search(&self, query: &str) -> CoreResult<Vec<Account>> {
        let search_pattern = format!("%{}%", query);

        let accounts = sqlx::query_as::<_, Account>(
            "SELECT * FROM accounts WHERE name LIKE ? OR CAST(account_number AS TEXT) LIKE ? ORDER BY account_number LIMIT 100",
        )
        .bind(&search_pattern)
        .bind(&search_pattern)
        .fetch_all(self.pool)
        .await?;

        Ok(accounts)
    }

    pub async fn update(&self, id: i64, update: UpdateAccount) -> CoreResult<Account> {
        let account = self.get_by_id(id).await?;

        let name = update.name.unwrap_or(account.name);
        let description = update.description.or(account.description);
        let active = update.active.unwrap_or(account.active);

        let updated = sqlx::query_as::<_, Account>(
            "UPDATE accounts SET name = ?, description = ?, active = ?, updated_at = datetime('now') WHERE id = ? RETURNING *",
        )
        .bind(&name)
        .bind(&description)
        .bind(active)
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        Ok(updated)
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        sqlx::query("DELETE FROM accounts WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::initialize_database;

    #[tokio::test]
    async fn test_account_crud() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let repo = AccountRepository::new(&pool);

        let account = repo
            .create(NewAccount {
                account_number: 9999,
                name: "Test Account".to_string(),
                account_type: Some(AccountType::Expense),
                description: Some("Test description".to_string()),
            })
            .await
            .unwrap();
        assert_eq!(account.account_number, 9999);

        let fetched = repo.get_by_number(9999).await.unwrap();
        assert_eq!(fetched.id, account.id);

        let updated = repo
            .update(
                account.id,
                UpdateAccount {
                    name: Some("Updated Account".to_string()),
                    description: None,
                    active: Some(false),
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, "Updated Account");
        assert!(!updated.active);

        repo.delete(account.id).await.unwrap();
        assert!(repo.get_by_id(account.id).await.is_err());
    }
}
