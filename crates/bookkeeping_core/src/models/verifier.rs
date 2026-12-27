use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Verifikat (Voucher) - The core document in Swedish bookkeeping
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Verifier {
    pub id: i64,
    pub series: String,
    pub number: i32,
    pub transaction_date: NaiveDate,
    pub registration_date: DateTime<Utc>,
    pub description: String,
    pub external_reference: Option<String>,
    pub fiscal_year_id: Option<i64>,
    pub is_locked: bool,
    pub corrected_by_id: Option<i64>,
    pub paperless_doc_id: Option<i64>,
    pub paperless_doc_title: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Verifier enriched with summary totals and attachment/receipt counts for list views
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifierSummary {
    #[serde(flatten)]
    pub verifier: Verifier,
    pub total_amount: f64,
    pub transaction_count: i64,
    pub attachment_count: i64,
    pub balanced: bool,
}

/// Create a new verifier (without ID, for insertion)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVerifier {
    pub series: String,
    pub number: i32,
    pub transaction_date: NaiveDate,
    pub description: String,
    pub external_reference: Option<String>,
    pub fiscal_year_id: Option<i64>,
    #[serde(default)]
    pub paperless_doc_id: Option<i64>,
    #[serde(default)]
    pub paperless_doc_title: Option<String>,
}

/// Atomic creation payload: verifier + its balanced transaction lines
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateVerifierWithTransactions {
    pub series: String,
    pub number: Option<i32>,
    pub transaction_date: NaiveDate,
    pub description: String,
    pub external_reference: Option<String>,
    pub fiscal_year_id: Option<i64>,
    #[serde(default)]
    pub paperless_doc_id: Option<i64>,
    #[serde(default)]
    pub paperless_doc_title: Option<String>,
    pub transactions: Vec<NewVerifierLine>,
}

/// A transaction line when creating a verifier atomically
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVerifierLine {
    pub account_id: i64,
    pub amount: String,
    pub description: Option<String>,
}

/// Update an existing verifier (only allowed if unlocked; linking Paperless doc is always allowed)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateVerifier {
    pub series: Option<String>,
    pub number: Option<i32>,
    pub transaction_date: Option<NaiveDate>,
    pub description: Option<String>,
    pub external_reference: Option<String>,
    pub fiscal_year_id: Option<i64>,
    pub is_locked: Option<bool>,
    pub paperless_doc_id: Option<Option<i64>>,
    pub paperless_doc_title: Option<Option<String>>,
}

impl Verifier {
    pub fn full_name(&self) -> String {
        format!("{}{}", self.series, self.number)
    }
}
