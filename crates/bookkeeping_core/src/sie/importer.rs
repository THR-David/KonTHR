use crate::db::{
    AccountRepository, FiscalYearRepository, OpeningBalanceRepository, SettingsRepository,
    TransactionRepository, VerifierRepository,
};
use crate::models::{
    NewFiscalYear, NewTransaction, NewVerifier, UpdateCompanySettings, UpsertOpeningBalance,
};
use crate::sie::parse_sie4;
use crate::CoreResult;
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SieImportSummary {
    pub company_name: Option<String>,
    pub fiscal_year_id: Option<i64>,
    pub fiscal_year_label: Option<String>,
    pub imported_fiscal_years: usize,
    pub imported_accounts: usize,
    pub imported_opening_balances: usize,
    pub imported_verifiers: usize,
    pub skipped_verifiers: usize,
    pub imported_transactions: usize,
    pub warnings: Vec<String>,
}

/// Parse and import a SIE4 file into the SQLite database.
pub async fn import_sie4_into_db(pool: &SqlitePool, raw_bytes: &[u8]) -> CoreResult<SieImportSummary> {
    let sie_doc = parse_sie4(raw_bytes)?;

    let mut warnings = Vec::new();
    let mut imported_fiscal_years = 0usize;
    let mut imported_accounts = 0usize;
    let mut imported_opening_balances = 0usize;
    let mut imported_verifiers = 0usize;
    let mut skipped_verifiers = 0usize;
    let mut imported_transactions = 0usize;

    // 1. Update company settings if still default/empty
    let settings_repo = SettingsRepository::new(pool);
    if let Ok(current_settings) = settings_repo.get().await {
        let mut update = UpdateCompanySettings::default();
        let mut changed = false;
        if (current_settings.company_name.is_empty()
            || current_settings.company_name == "Min Enskilda Firma")
            && sie_doc.company_name.is_some()
        {
            update.company_name = sie_doc.company_name.clone();
            changed = true;
        }
        if current_settings.org_number.is_empty() && sie_doc.org_number.is_some() {
            update.org_number = sie_doc.org_number.clone();
            changed = true;
        }
        if current_settings.address.is_empty() && sie_doc.address.is_some() {
            update.address = sie_doc.address.clone();
            changed = true;
        }
        if changed {
            let _ = settings_repo.update(update).await;
        }
    }

    // 2. Import current fiscal year (index == 0, or first available)
    let fy_repo = FiscalYearRepository::new(pool);
    let primary_sie_fy = sie_doc
        .fiscal_years
        .iter()
        .find(|f| f.index == 0)
        .or_else(|| sie_doc.fiscal_years.first());

    let mut target_fy_id: Option<i64> = None;
    let mut target_fy_label: Option<String> = None;

    if let Some(fy) = primary_sie_fy {
        if let Some(existing) = fy_repo.find_by_dates(&fy.start_date, &fy.end_date).await? {
            let _ = fy_repo.set_active(existing.id).await;
            target_fy_id = Some(existing.id);
            target_fy_label = Some(existing.description);
        } else {
            let label = format!("Räkenskapsår {}", &fy.start_date[..4]);
            match fy_repo
                .create(NewFiscalYear {
                    start_date: fy.start_date.clone(),
                    end_date: fy.end_date.clone(),
                    description: label.clone(),
                    is_active: true,
                })
                .await
            {
                Ok(created) => {
                    imported_fiscal_years += 1;
                    target_fy_id = Some(created.id);
                    target_fy_label = Some(label);
                }
                Err(e) => warnings.push(format!("Kunde inte skapa räkenskapsår: {}", e)),
            }
        }
    } else if let Some(active) = fy_repo.get_active().await? {
        target_fy_id = Some(active.id);
        target_fy_label = Some(active.description);
    }

    // 3. Import accounts
    let acc_repo = AccountRepository::new(pool);
    for acc in &sie_doc.accounts {
        if acc_repo.get_by_number(acc.account_number).await.is_err() {
            match acc_repo.get_or_create(acc.account_number, &acc.name).await {
                Ok(_) => imported_accounts += 1,
                Err(e) => warnings.push(format!("Konto {}: {}", acc.account_number, e)),
            }
        }
    }

    // 4. Import opening balances (#IB for year_index 0)
    if let Some(fy_id) = target_fy_id {
        let ob_repo = OpeningBalanceRepository::new(pool);
        for ib in sie_doc.opening_balances.iter().filter(|b| b.year_index == 0) {
            let acc = acc_repo
                .get_or_create(ib.account_number, &format!("Konto {}", ib.account_number))
                .await?;
            match ob_repo
                .upsert(UpsertOpeningBalance {
                    fiscal_year_id: fy_id,
                    account_id: acc.id,
                    amount: ib.amount.clone(),
                })
                .await
            {
                Ok(_) => imported_opening_balances += 1,
                Err(e) => warnings.push(format!("IB konto {}: {}", ib.account_number, e)),
            }
        }
    }

    // 5. Import verifiers & transactions
    let ver_repo = VerifierRepository::new(pool);
    let tx_repo = TransactionRepository::new(pool);

    for ver in &sie_doc.verifiers {
        let parsed_date = match NaiveDate::parse_from_str(&ver.transaction_date, "%Y-%m-%d") {
            Ok(d) => d,
            Err(e) => {
                warnings.push(format!(
                    "Verifikat {}{}: ogiltigt datum '{}': {}",
                    ver.series, ver.number, ver.transaction_date, e
                ));
                skipped_verifiers += 1;
                continue;
            }
        };

        let created_ver = match ver_repo
            .create(NewVerifier {
                series: ver.series.clone(),
                number: ver.number,
                transaction_date: parsed_date,
                description: ver.description.clone(),
                external_reference: None,
                fiscal_year_id: target_fy_id,
                paperless_doc_id: None,
                paperless_doc_title: None,
            })
            .await
        {
            Ok(v) => v,
            Err(_) => {
                // Likely duplicate (fiscal_year_id, series, number) on re-import
                skipped_verifiers += 1;
                continue;
            }
        };

        imported_verifiers += 1;

        for t in &ver.transactions {
            let acc = acc_repo
                .get_or_create(t.account_number, &format!("Konto {}", t.account_number))
                .await?;
            match tx_repo
                .create(NewTransaction {
                    verifier_id: created_ver.id,
                    account_id: acc.id,
                    amount: t.amount.clone(),
                    description: t.description.clone(),
                })
                .await
            {
                Ok(_) => imported_transactions += 1,
                Err(e) => warnings.push(format!(
                    "Verifikat {}{} transaktion konto {}: {}",
                    ver.series, ver.number, t.account_number, e
                )),
            }
        }
    }

    Ok(SieImportSummary {
        company_name: sie_doc.company_name,
        fiscal_year_id: target_fy_id,
        fiscal_year_label: target_fy_label,
        imported_fiscal_years,
        imported_accounts,
        imported_opening_balances,
        imported_verifiers,
        skipped_verifiers,
        imported_transactions,
        warnings,
    })
}
