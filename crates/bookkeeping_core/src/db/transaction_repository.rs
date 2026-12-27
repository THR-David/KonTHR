use crate::models::{NewTransaction, Transaction, UpdateTransaction};
use crate::money::ore_to_f64;
use crate::{CoreError, CoreResult};
use sqlx::SqlitePool;

pub struct TransactionRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> TransactionRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, new_transaction: NewTransaction) -> CoreResult<Transaction> {
        let normalized_amount =
            Transaction::validate_and_normalize_amount(&new_transaction.amount)
                .map_err(CoreError::Validation)?;

        let result = sqlx::query_as::<_, Transaction>(
            r#"
            INSERT INTO transactions (verifier_id, account_id, amount, description)
            VALUES (?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(new_transaction.verifier_id)
        .bind(new_transaction.account_id)
        .bind(&normalized_amount)
        .bind(&new_transaction.description)
        .fetch_one(self.pool)
        .await?;

        Ok(result)
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<Transaction> {
        let transaction =
            sqlx::query_as::<_, Transaction>("SELECT * FROM transactions WHERE id = ?")
                .bind(id)
                .fetch_optional(self.pool)
                .await?
                .ok_or_else(|| CoreError::NotFound(format!("Transaktion {} hittades inte", id)))?;

        Ok(transaction)
    }

    pub async fn list_by_verifier(&self, verifier_id: i64) -> CoreResult<Vec<Transaction>> {
        let transactions = sqlx::query_as::<_, Transaction>(
            "SELECT * FROM transactions WHERE verifier_id = ? ORDER BY id",
        )
        .bind(verifier_id)
        .fetch_all(self.pool)
        .await?;

        Ok(transactions)
    }

    pub async fn list_by_account(&self, account_id: i64) -> CoreResult<Vec<Transaction>> {
        let transactions = sqlx::query_as::<_, Transaction>(
            "SELECT * FROM transactions WHERE account_id = ? ORDER BY created_at DESC",
        )
        .bind(account_id)
        .fetch_all(self.pool)
        .await?;

        Ok(transactions)
    }

    pub async fn get_verifier_balance_ore(&self, verifier_id: i64) -> CoreResult<i64> {
        let transactions = self.list_by_verifier(verifier_id).await?;
        let sum: i64 = transactions.iter().map(|t| t.amount_ore()).sum();
        Ok(sum)
    }

    pub async fn validate_verifier_balanced(&self, verifier_id: i64) -> CoreResult<bool> {
        Ok(self.get_verifier_balance_ore(verifier_id).await? == 0)
    }

    pub async fn get_verifier_balance(&self, verifier_id: i64) -> CoreResult<f64> {
        Ok(ore_to_f64(self.get_verifier_balance_ore(verifier_id).await?))
    }

    pub async fn update(&self, id: i64, update: UpdateTransaction) -> CoreResult<Transaction> {
        let transaction = self.get_by_id(id).await?;

        let account_id = update.account_id.unwrap_or(transaction.account_id);
        let description = update.description.or(transaction.description);

        let amount = if let Some(new_amount) = &update.amount {
            Transaction::validate_and_normalize_amount(new_amount)
                .map_err(CoreError::Validation)?
        } else {
            transaction.amount
        };

        let updated = sqlx::query_as::<_, Transaction>(
            "UPDATE transactions SET account_id = ?, amount = ?, description = ?, updated_at = datetime('now') WHERE id = ? RETURNING *",
        )
        .bind(account_id)
        .bind(&amount)
        .bind(&description)
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        Ok(updated)
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        sqlx::query("DELETE FROM transactions WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{initialize_database, AccountRepository, VerifierRepository};
    use crate::models::{AccountType, NewAccount, NewVerifier};
    use chrono::NaiveDate;

    #[tokio::test]
    async fn test_transaction_crud() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let verifier_repo = VerifierRepository::new(&pool);
        let account_repo = AccountRepository::new(&pool);
        let transaction_repo = TransactionRepository::new(&pool);

        let verifier = verifier_repo
            .create(NewVerifier {
                series: "A".to_string(),
                number: 1,
                transaction_date: NaiveDate::from_ymd_opt(2026, 2, 2).unwrap(),
                description: "Test transaction".to_string(),
                external_reference: None,
                fiscal_year_id: None,
                paperless_doc_id: None,
                paperless_doc_title: None,
            })
            .await
            .unwrap();

        let debit_account = account_repo.get_by_number(5010).await.unwrap();
        let credit_account = account_repo.get_by_number(1930).await.unwrap();

        let debit = transaction_repo
            .create(NewTransaction {
                verifier_id: verifier.id,
                account_id: debit_account.id,
                amount: "5000.00".to_string(),
                description: Some("Rent payment".to_string()),
            })
            .await
            .unwrap();
        assert_eq!(debit.amount, "5000.00");

        let _credit = transaction_repo
            .create(NewTransaction {
                verifier_id: verifier.id,
                account_id: credit_account.id,
                amount: "-5000.00".to_string(),
                description: Some("Rent payment".to_string()),
            })
            .await
            .unwrap();

        assert!(transaction_repo.validate_verifier_balanced(verifier.id).await.unwrap());

        let updated = transaction_repo
            .update(
                debit.id,
                UpdateTransaction {
                    amount: Some("6000.00".to_string()),
                    account_id: None,
                    description: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.amount, "6000.00");
        assert!(!transaction_repo.validate_verifier_balanced(verifier.id).await.unwrap());

        // Custom account check
        let custom = account_repo
            .create(NewAccount {
                account_number: 5099,
                name: "Extra".to_string(),
                account_type: Some(AccountType::Expense),
                description: None,
            })
            .await
            .unwrap();
        assert_eq!(custom.account_number, 5099);

        transaction_repo.delete(debit.id).await.unwrap();
        assert_eq!(transaction_repo.list_by_verifier(verifier.id).await.unwrap().len(), 1);
    }
}
