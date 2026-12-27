use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct CompanySettings {
    pub id: i64,
    pub company_name: String,
    pub org_number: String,
    pub address: String,
    pub postal_code: String,
    pub city: String,
    pub vat_reporting_period: String,
    pub accounting_method: String,
    pub paperless_url: String,
    pub paperless_token: String,
    pub paperless_inbox_tag: String,
    pub paperless_booked_tag: String,
    pub vat_number: String,
    pub f_skatt: bool,
    pub bankgiro: String,
    pub plusgiro: String,
    pub bank_account: String,
    pub swish: String,
    pub email: String,
    pub phone: String,
    pub next_invoice_number: i32,
    pub default_payment_days: i32,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCompanySettings {
    pub company_name: Option<String>,
    pub org_number: Option<String>,
    pub address: Option<String>,
    pub postal_code: Option<String>,
    pub city: Option<String>,
    pub vat_reporting_period: Option<String>,
    pub accounting_method: Option<String>,
    pub paperless_url: Option<String>,
    pub paperless_token: Option<String>,
    pub paperless_inbox_tag: Option<String>,
    pub paperless_booked_tag: Option<String>,
    pub vat_number: Option<String>,
    pub f_skatt: Option<bool>,
    pub bankgiro: Option<String>,
    pub plusgiro: Option<String>,
    pub bank_account: Option<String>,
    pub swish: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub next_invoice_number: Option<i32>,
    pub default_payment_days: Option<i32>,
}
