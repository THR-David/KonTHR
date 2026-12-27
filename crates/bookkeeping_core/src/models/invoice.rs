use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    pub id: i64,
    pub name: String,
    pub org_number: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
    pub reference: String,
    pub payment_terms_days: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCustomer {
    pub name: String,
    #[serde(default)]
    pub org_number: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub postal_code: String,
    #[serde(default)]
    pub city: String,
    #[serde(default = "default_country")]
    pub country: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default = "default_terms")]
    pub payment_terms_days: i32,
}

fn default_country() -> String {
    "Sverige".to_string()
}

fn default_terms() -> i32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCustomer {
    pub name: Option<String>,
    pub org_number: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub postal_code: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub reference: Option<String>,
    pub payment_terms_days: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceRow {
    pub id: i64,
    pub invoice_number: i32,
    pub customer_id: i64,
    pub fiscal_year_id: Option<i64>,
    pub issue_date: String,
    pub due_date: String,
    pub paid_date: Option<String>,
    pub status: String, // draft | sent | paid | cancelled
    pub our_reference: String,
    pub your_reference: String,
    pub notes: String,
    pub currency: String,
    pub subtotal_ore: i64,
    pub vat_ore: i64,
    pub total_ore: i64,
    pub sent_verifier_id: Option<i64>,
    pub paid_verifier_id: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceLineRow {
    pub id: i64,
    pub invoice_id: i64,
    pub position: i32,
    pub description: String,
    pub quantity: String,
    pub unit: String,
    pub unit_price_ore: i64,
    pub vat_rate: i32,
    pub line_net_ore: i64,
    pub line_vat_ore: i64,
    pub line_total_ore: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceLine {
    pub id: i64,
    pub position: i32,
    pub description: String,
    pub quantity: String,
    pub unit: String,
    pub unit_price: f64,
    pub vat_rate: i32,
    pub line_net: f64,
    pub line_vat: f64,
    pub line_total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invoice {
    pub id: i64,
    pub invoice_number: i32,
    pub customer_id: i64,
    pub customer: Customer,
    pub fiscal_year_id: Option<i64>,
    pub issue_date: String,
    pub due_date: String,
    pub paid_date: Option<String>,
    pub status: String,
    pub our_reference: String,
    pub your_reference: String,
    pub notes: String,
    pub currency: String,
    pub subtotal: f64,
    pub vat_total: f64,
    pub total: f64,
    pub sent_verifier_id: Option<i64>,
    pub paid_verifier_id: Option<i64>,
    pub lines: Vec<InvoiceLine>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceLineInput {
    pub description: String,
    pub quantity: String,
    #[serde(default = "default_unit")]
    pub unit: String,
    pub unit_price: String, // SEK exkl. moms string e.g. "950.00"
    #[serde(default = "default_vat")]
    pub vat_rate: i32, // 0, 6, 12, 25
}

fn default_unit() -> String {
    "st".to_string()
}

fn default_vat() -> i32 {
    25
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInvoicePayload {
    pub customer_id: i64,
    pub fiscal_year_id: Option<i64>,
    pub invoice_number: Option<i32>,
    pub issue_date: String,
    pub due_date: String,
    #[serde(default)]
    pub our_reference: String,
    #[serde(default)]
    pub your_reference: String,
    #[serde(default)]
    pub notes: String,
    pub lines: Vec<InvoiceLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkInvoicePaidPayload {
    pub paid_date: String,
    #[serde(default = "default_true")]
    pub create_verifier: bool,
    pub bank_account_number: Option<i32>, // Default 1930
}

fn default_true() -> bool {
    true
}
