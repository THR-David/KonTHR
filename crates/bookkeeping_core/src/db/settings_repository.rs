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
        // Ensure singleton row exists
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

        let updated = sqlx::query_as::<_, CompanySettings>(
            r#"
            UPDATE company_settings
            SET company_name = ?, org_number = ?, address = ?, postal_code = ?, city = ?,
                vat_reporting_period = ?, accounting_method = ?,
                paperless_url = ?, paperless_token = ?, paperless_inbox_tag = ?, paperless_booked_tag = ?,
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
        .fetch_one(self.pool)
        .await?;

        Ok(updated)
    }
}
