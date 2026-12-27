use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct VerifierTemplateRow {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub default_series: String,
    pub category: String,
    pub match_keywords: String,
    pub usage_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct VerifierTemplateLine {
    pub id: i64,
    pub template_id: i64,
    pub position: i32,
    pub account_number: i32,
    pub side: String,        // "debit" | "credit"
    pub amount_mode: String, // "total" | "net_25" | "vat_25" | "net_12" | "vat_12" | "net_6" | "vat_6" | "vat_25_of_total" | "fixed" | "remainder"
    pub fixed_amount: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifierTemplate {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub default_series: String,
    pub category: String,
    pub match_keywords: String,
    pub usage_count: i64,
    pub lines: Vec<VerifierTemplateLine>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateLineInput {
    pub account_number: i32,
    pub side: String,
    pub amount_mode: String,
    #[serde(default)]
    pub fixed_amount: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertVerifierTemplate {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_series")]
    pub default_series: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default)]
    pub match_keywords: String,
    pub lines: Vec<TemplateLineInput>,
}

fn default_series() -> String {
    "A".to_string()
}

fn default_category() -> String {
    "inköp".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTemplateFromVerifierPayload {
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub match_keywords: String,
    #[serde(default)]
    pub keep_fixed_amounts: bool,
}
