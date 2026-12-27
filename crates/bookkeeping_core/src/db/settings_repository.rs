use crate::models::{CompanySettings, UpdateCompanySettings};
use crate::CoreResult;
use sqlx::SqlitePool;

pub struct SettingsRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> SettingsRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn get(&self) -> CoreResult<CompanySettings> {
        sqlx::query("INSERT OR IGNORE INTO company_settings (id) VALUES (1)")
            .execute(self.pool)
            .await?;

        let settings = sqlx::query_as::<_, CompanySettings>(
            "SELECT * FROM company_settings WHERE id = 1",
        )
        .fetch_one(self.pool)
        .await?;

        Ok(settings)
    }

    pub async fn update(&self, update: UpdateCompanySettings) -> CoreResult<CompanySettings> {
        let current = self.get().await?;

        let company_name = update.company_name.unwrap_or(current.company_name);
        let org_number = update.org_number.unwrap_or(current.org_number);
        let address = update.address.unwrap_or(current.address);
        let postal_code = update.postal_code.unwrap_or(current.postal_code);
        let city = update.city.unwrap_or(current.city);
        let vat_reporting_period = update
            .vat_reporting_period
            .unwrap_or(current.vat_reporting_period);
        let accounting_method = update
            .accounting_method
            .unwrap_or(current.accounting_method);
        let paperless_url = update
            .paperless_url
            .map(|u| u.trim().trim_end_matches('/').to_string())
            .unwrap_or(current.paperless_url);
        let paperless_token = update
            .paperless_token
            .map(|t| t.trim().to_string())
            .unwrap_or(current.paperless_token);
        let paperless_inbox_tag = update
            .paperless_inbox_tag
            .map(|t| t.trim().to_string())
            .unwrap_or(current.paperless_inbox_tag);
        let paperless_booked_tag = update
            .paperless_booked_tag
            .map(|t| t.trim().to_string())
            .unwrap_or(current.paperless_booked_tag);
        let vat_number = update.vat_number.unwrap_or(current.vat_number);
        let f_skatt = update.f_skatt.unwrap_or(current.f_skatt);
        let bankgiro = update.bankgiro.unwrap_or(current.bankgiro);
        let plusgiro = update.plusgiro.unwrap_or(current.plusgiro);
        let bank_account = update.bank_account.unwrap_or(current.bank_account);
        let swish = update.swish.unwrap_or(current.swish);
        let email = update.email.unwrap_or(current.email);
        let phone = update.phone.unwrap_or(current.phone);
        let next_invoice_number = update
            .next_invoice_number
            .unwrap_or(current.next_invoice_number)
            .max(1);
        let default_payment_days = update
            .default_payment_days
            .unwrap_or(current.default_payment_days)
            .max(0);

        let updated = sqlx::query_as::<_, CompanySettings>(
            r#"
            UPDATE company_settings
            SET company_name = ?, org_number = ?, address = ?, postal_code = ?, city = ?,
                vat_reporting_period = ?, accounting_method = ?,
                paperless_url = ?, paperless_token = ?, paperless_inbox_tag = ?, paperless_booked_tag = ?,
                vat_number = ?, f_skatt = ?, bankgiro = ?, plusgiro = ?, bank_account = ?,
                swish = ?, email = ?, phone = ?, next_invoice_number = ?, default_payment_days = ?,
                updated_at = datetime('now')
            WHERE id = 1
            RETURNING *
            "#,
        )
        .bind(&company_name)
        .bind(&org_number)
        .bind(&address)
        .bind(&postal_code)
        .bind(&city)
        .bind(&vat_reporting_period)
        .bind(&accounting_method)
        .bind(&paperless_url)
        .bind(&paperless_token)
        .bind(&paperless_inbox_tag)
        .bind(&paperless_booked_tag)
        .bind(&vat_number)
        .bind(f_skatt)
        .bind(&bankgiro)
        .bind(&plusgiro)
        .bind(&bank_account)
        .bind(&swish)
        .bind(&email)
        .bind(&phone)
        .bind(next_invoice_number)
        .bind(default_payment_days)
        .fetch_one(self.pool)
        .await?;

        Ok(updated)
    }
}
