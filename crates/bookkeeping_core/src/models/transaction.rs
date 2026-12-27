use crate::money::{format_ore_to_sek, ore_to_f64, parse_sek_to_ore};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Transaction entry for double-entry bookkeeping
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: i64,
    pub verifier_id: i64,
    pub account_id: i64,
    /// Amount in SEK with 2 decimal places (positive = debit, negative = credit)
    pub amount: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New transaction for creation
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTransaction {
    pub verifier_id: i64,
    pub account_id: i64,
    pub amount: String,
    pub description: Option<String>,
}

/// Transaction update
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTransaction {
    pub account_id: Option<i64>,
    pub amount: Option<String>,
    pub description: Option<String>,
}

impl Transaction {
    /// Validate and normalize amount string to exact 2-decimal SEK format
    pub fn validate_and_normalize_amount(amount: &str) -> Result<String, String> {
        let ore = parse_sek_to_ore(amount)?;
        Ok(format_ore_to_sek(ore))
    }

    pub fn validate_amount(amount: &str) -> Result<(), String> {
        parse_sek_to_ore(amount).map(|_| ())
    }

    pub fn amount_ore(&self) -> i64 {
        parse_sek_to_ore(&self.amount).unwrap_or(0)
    }

    pub fn amount_as_f64(&self) -> f64 {
        ore_to_f64(self.amount_ore())
    }
}
