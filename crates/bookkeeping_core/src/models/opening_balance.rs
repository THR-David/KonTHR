use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct OpeningBalance {
    pub id: i64,
    pub fiscal_year_id: i64,
    pub account_id: i64,
    pub amount: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct OpeningBalanceWithAccount {
    pub id: i64,
    pub fiscal_year_id: i64,
    pub account_id: i64,
    pub account_number: i32,
    pub account_name: String,
    pub amount: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertOpeningBalance {
    pub fiscal_year_id: i64,
    pub account_id: i64,
    pub amount: String,
}
