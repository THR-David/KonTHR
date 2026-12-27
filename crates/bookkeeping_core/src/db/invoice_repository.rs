use crate::db::{AccountRepository, SettingsRepository, VerifierRepository};
use crate::models::{
    CreateInvoicePayload, CreateVerifierWithTransactions, Customer, Invoice, InvoiceLine,
    InvoiceLineInput, InvoiceLineRow, InvoiceRow, MarkInvoicePaidPayload, NewCustomer,
    NewVerifierLine, UpdateCustomer,
};
use crate::money::{format_ore_to_sek, ore_to_f64, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use chrono::NaiveDate;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

pub struct CustomerRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> CustomerRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn list(&self) -> CoreResult<Vec<Customer>> {
        let rows = sqlx::query_as::<_, Customer>("SELECT * FROM customers ORDER BY name ASC")
            .fetch_all(self.pool)
            .await?;
        Ok(rows)
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<Customer> {
        let row = sqlx::query_as::<_, Customer>("SELECT * FROM customers WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Kund {} hittades inte", id)))?;
        Ok(row)
    }

    pub async fn create(&self, new_c: NewCustomer) -> CoreResult<Customer> {
        if new_c.name.trim().is_empty() {
            return Err(CoreError::Validation("Kundnamn krävs".to_string()));
        }
        let row = sqlx::query_as::<_, Customer>(
            r#"
            INSERT INTO customers (
                name, org_number, email, phone, address, postal_code, city, country, reference, payment_terms_days
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(new_c.name.trim())
        .bind(new_c.org_number.trim())
        .bind(new_c.email.trim())
        .bind(new_c.phone.trim())
        .bind(new_c.address.trim())
        .bind(new_c.postal_code.trim())
        .bind(new_c.city.trim())
        .bind(new_c.country.trim())
        .bind(new_c.reference.trim())
        .bind(new_c.payment_terms_days.max(0))
        .fetch_one(self.pool)
        .await?;
        Ok(row)
    }

    pub async fn update(&self, id: i64, u: UpdateCustomer) -> CoreResult<Customer> {
        let c = self.get_by_id(id).await?;
        let row = sqlx::query_as::<_, Customer>(
            r#"
            UPDATE customers
            SET name = ?, org_number = ?, email = ?, phone = ?, address = ?,
                postal_code = ?, city = ?, country = ?, reference = ?,
                payment_terms_days = ?, updated_at = datetime('now')
            WHERE id = ?
            RETURNING *
            "#,
        )
        .bind(u.name.unwrap_or(c.name).trim())
        .bind(u.org_number.unwrap_or(c.org_number).trim())
        .bind(u.email.unwrap_or(c.email).trim())
        .bind(u.phone.unwrap_or(c.phone).trim())
        .bind(u.address.unwrap_or(c.address).trim())
        .bind(u.postal_code.unwrap_or(c.postal_code).trim())
        .bind(u.city.unwrap_or(c.city).trim())
        .bind(u.country.unwrap_or(c.country).trim())
        .bind(u.reference.unwrap_or(c.reference).trim())
        .bind(u.payment_terms_days.unwrap_or(c.payment_terms_days).max(0))
        .bind(id)
        .fetch_one(self.pool)
        .await?;
        Ok(row)
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        sqlx::query("DELETE FROM customers WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }
}

pub struct InvoiceRepository<'a> {
    pool: &'a SqlitePool,
}

fn compute_line_amounts(line: &InvoiceLineInput) -> CoreResult<(i64, i64, i64, i64)> {
    if ![0, 6, 12, 25].contains(&line.vat_rate) {
        return Err(CoreError::Validation(format!(
            "Ogiltig momssats: {}% (tillåtna: 0, 6, 12, 25)",
            line.vat_rate
        )));
    }
    let qty: f64 = line
        .quantity
        .trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| CoreError::Validation(format!("Ogiltigt antal: {}", line.quantity)))?;
    let unit_price_ore = parse_sek_to_ore(&line.unit_price).map_err(CoreError::Validation)?;
    let line_net_ore = ((unit_price_ore as f64) * qty).round() as i64;
    let line_vat_ore = ((line_net_ore as f64) * (line.vat_rate as f64) / 100.0).round() as i64;
    let line_total_ore = line_net_ore + line_vat_ore;
    Ok((unit_price_ore, line_net_ore, line_vat_ore, line_total_ore))
}

impl<'a> InvoiceRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    async fn hydrate(&self, row: InvoiceRow) -> CoreResult<Invoice> {
        let customer = CustomerRepository::new(self.pool)
            .get_by_id(row.customer_id)
            .await?;
        let raw_lines = sqlx::query_as::<_, InvoiceLineRow>(
            "SELECT * FROM invoice_lines WHERE invoice_id = ? ORDER BY position ASC, id ASC",
        )
        .bind(row.id)
        .fetch_all(self.pool)
        .await?;

        let lines = raw_lines
            .into_iter()
            .map(|l| InvoiceLine {
                id: l.id,
                position: l.position,
                description: l.description,
                quantity: l.quantity,
                unit: l.unit,
                unit_price: ore_to_f64(l.unit_price_ore),
                vat_rate: l.vat_rate,
                line_net: ore_to_f64(l.line_net_ore),
                line_vat: ore_to_f64(l.line_vat_ore),
                line_total: ore_to_f64(l.line_total_ore),
            })
            .collect();

        Ok(Invoice {
            id: row.id,
            invoice_number: row.invoice_number,
            customer_id: row.customer_id,
            customer,
            fiscal_year_id: row.fiscal_year_id,
            issue_date: row.issue_date,
            due_date: row.due_date,
            paid_date: row.paid_date,
            status: row.status,
            our_reference: row.our_reference,
            your_reference: row.your_reference,
            notes: row.notes,
            currency: row.currency,
            subtotal: ore_to_f64(row.subtotal_ore),
            vat_total: ore_to_f64(row.vat_ore),
            total: ore_to_f64(row.total_ore),
            sent_verifier_id: row.sent_verifier_id,
            paid_verifier_id: row.paid_verifier_id,
            lines,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }

    pub async fn list(&self, fiscal_year_id: Option<i64>) -> CoreResult<Vec<Invoice>> {
        let rows = if let Some(fy_id) = fiscal_year_id {
            sqlx::query_as::<_, InvoiceRow>(
                "SELECT * FROM invoices WHERE fiscal_year_id = ? OR fiscal_year_id IS NULL ORDER BY invoice_number DESC",
            )
            .bind(fy_id)
            .fetch_all(self.pool)
            .await?
        } else {
            sqlx::query_as::<_, InvoiceRow>(
                "SELECT * FROM invoices ORDER BY invoice_number DESC",
            )
            .fetch_all(self.pool)
            .await?
        };

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(self.hydrate(r).await?);
        }
        Ok(out)
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<Invoice> {
        let row = sqlx::query_as::<_, InvoiceRow>("SELECT * FROM invoices WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Faktura {} hittades inte", id)))?;
        self.hydrate(row).await
    }

    pub async fn next_invoice_number(&self) -> CoreResult<i32> {
        let settings = SettingsRepository::new(self.pool).get().await?;
        let max_existing: Option<(Option<i32>,)> =
            sqlx::query_as("SELECT MAX(invoice_number) FROM invoices")
                .fetch_optional(self.pool)
                .await?;
        let max_inv = max_existing.and_then(|(n,)| n).unwrap_or(0);
        Ok(settings.next_invoice_number.max(max_inv + 1))
    }

    pub async fn create(&self, payload: CreateInvoicePayload) -> CoreResult<Invoice> {
        if payload.lines.is_empty() {
            return Err(CoreError::Validation(
                "Fakturan måste innehålla minst en rad".to_string(),
            ));
        }

        // Validate dates
        NaiveDate::parse_from_str(&payload.issue_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt fakturadatum".to_string()))?;
        NaiveDate::parse_from_str(&payload.due_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt förfallodatum".to_string()))?;

        // Ensure customer exists
        let _ = CustomerRepository::new(self.pool)
            .get_by_id(payload.customer_id)
            .await?;

        let invoice_number = match payload.invoice_number {
            Some(n) if n > 0 => n,
            _ => self.next_invoice_number().await?,
        };

        let mut computed_lines = Vec::with_capacity(payload.lines.len());
        let mut subtotal_ore: i64 = 0;
        let mut vat_ore: i64 = 0;
        let mut total_ore: i64 = 0;

        for (idx, line) in payload.lines.iter().enumerate() {
            if line.description.trim().is_empty() {
                return Err(CoreError::Validation(
                    "Alla fakturarader måste ha en beskrivning".to_string(),
                ));
            }
            let (unit_price_ore, net_ore, l_vat_ore, l_total_ore) = compute_line_amounts(line)?;
            subtotal_ore += net_ore;
            vat_ore += l_vat_ore;
            total_ore += l_total_ore;
            computed_lines.push((
                idx as i32,
                line.description.trim().to_string(),
                line.quantity.trim().replace(',', "."),
                line.unit.trim().to_string(),
                unit_price_ore,
                line.vat_rate,
                net_ore,
                l_vat_ore,
                l_total_ore,
            ));
        }

        let mut tx = self.pool.begin().await?;

        let inv_row = sqlx::query_as::<_, InvoiceRow>(
            r#"
            INSERT INTO invoices (
                invoice_number, customer_id, fiscal_year_id, issue_date, due_date,
                status, our_reference, your_reference, notes, currency,
                subtotal_ore, vat_ore, total_ore
            )
            VALUES (?, ?, ?, ?, ?, 'draft', ?, ?, ?, 'SEK', ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(invoice_number)
        .bind(payload.customer_id)
        .bind(payload.fiscal_year_id)
        .bind(&payload.issue_date)
        .bind(&payload.due_date)
        .bind(payload.our_reference.trim())
        .bind(payload.your_reference.trim())
        .bind(payload.notes.trim())
        .bind(subtotal_ore)
        .bind(vat_ore)
        .bind(total_ore)
        .fetch_one(&mut *tx)
        .await?;

        for (pos, desc, qty, unit, up, vr, net, vat, tot) in computed_lines {
            sqlx::query(
                r#"
                INSERT INTO invoice_lines (
                    invoice_id, position, description, quantity, unit,
                    unit_price_ore, vat_rate, line_net_ore, line_vat_ore, line_total_ore
                )
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(inv_row.id)
            .bind(pos)
            .bind(&desc)
            .bind(&qty)
            .bind(&unit)
            .bind(up)
            .bind(vr)
            .bind(net)
            .bind(vat)
            .bind(tot)
            .execute(&mut *tx)
            .await?;
        }

        // Advance next_invoice_number in settings
        sqlx::query(
            "UPDATE company_settings SET next_invoice_number = MAX(next_invoice_number, ?) WHERE id = 1",
        )
        .bind(invoice_number + 1)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        self.hydrate(inv_row).await
    }

    /// Helper: build credit sales + VAT lines grouped by VAT rate for an invoice
    async fn build_sales_credit_lines(&self, invoice_id: i64) -> CoreResult<Vec<NewVerifierLine>> {
        let raw_lines = sqlx::query_as::<_, InvoiceLineRow>(
            "SELECT * FROM invoice_lines WHERE invoice_id = ?",
        )
        .bind(invoice_id)
        .fetch_all(self.pool)
        .await?;

        let mut net_by_rate: BTreeMap<i32, i64> = BTreeMap::new();
        let mut vat_by_rate: BTreeMap<i32, i64> = BTreeMap::new();
        for l in raw_lines {
            *net_by_rate.entry(l.vat_rate).or_insert(0) += l.line_net_ore;
            *vat_by_rate.entry(l.vat_rate).or_insert(0) += l.line_vat_ore;
        }

        let acc_repo = AccountRepository::new(self.pool);
        let mut ver_lines = Vec::new();

        for (rate, net_ore) in net_by_rate {
            if net_ore == 0 {
                continue;
            }
            let (sales_acc_num, sales_name) = match rate {
                25 => (3001, "Försäljning inom Sverige, 25% moms"),
                12 => (3002, "Försäljning inom Sverige, 12% moms"),
                6 => (3003, "Försäljning inom Sverige, 6% moms"),
                _ => (3004, "Försäljning inom Sverige, momsfri"),
            };
            let sales_acc = acc_repo.get_or_create(sales_acc_num, sales_name).await?;
            ver_lines.push(NewVerifierLine {
                account_id: sales_acc.id,
                amount: format_ore_to_sek(-net_ore),
                description: Some(format!("Försäljning {}% moms", rate)),
            });
        }

        for (rate, vat_ore) in vat_by_rate {
            if vat_ore == 0 {
                continue;
            }
            let (vat_acc_num, vat_name) = match rate {
                25 => (2611, "Utgående moms på försäljning inom Sverige, 25%"),
                12 => (2621, "Utgående moms på försäljning inom Sverige, 12%"),
                6 => (2631, "Utgående moms på försäljning inom Sverige, 6%"),
                _ => continue,
            };
            let vat_acc = acc_repo.get_or_create(vat_acc_num, vat_name).await?;
            ver_lines.push(NewVerifierLine {
                account_id: vat_acc.id,
                amount: format_ore_to_sek(-vat_ore),
                description: Some(format!("Utgående moms {}%", rate)),
            });
        }

        Ok(ver_lines)
    }

    /// Mark draft invoice as sent. If accounting_method == 'fakturametoden', automatically books Kundfordran (1510).
    pub async fn mark_sent(&self, id: i64) -> CoreResult<Invoice> {
        let row = sqlx::query_as::<_, InvoiceRow>("SELECT * FROM invoices WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Faktura {} hittades inte", id)))?;

        if row.status != "draft" {
            return Err(CoreError::Validation(
                "Endast utkast kan markeras som skickade".to_string(),
            ));
        }

        let settings = SettingsRepository::new(self.pool).get().await?;
        let mut sent_verifier_id = row.sent_verifier_id;

        if settings.accounting_method == "fakturametoden" && sent_verifier_id.is_none() && row.total_ore > 0 {
            let customer = CustomerRepository::new(self.pool)
                .get_by_id(row.customer_id)
                .await?;
            let acc_repo = AccountRepository::new(self.pool);
            let ar_acc = acc_repo.get_or_create(1510, "Kundfordringar").await?;
            let mut tx_lines = vec![NewVerifierLine {
                account_id: ar_acc.id,
                amount: format_ore_to_sek(row.total_ore),
                description: Some(format!("Kundfordran faktura #{}", row.invoice_number)),
            }];
            tx_lines.extend(self.build_sales_credit_lines(row.id).await?);

            let date = NaiveDate::parse_from_str(&row.issue_date, "%Y-%m-%d")
                .map_err(|_| CoreError::Validation("Ogiltigt fakturadatum".to_string()))?;

            let (ver, _) = VerifierRepository::new(self.pool)
                .create_with_transactions(CreateVerifierWithTransactions {
                    series: "KU".to_string(),
                    number: None,
                    transaction_date: date,
                    description: format!("Kundfaktura #{} — {}", row.invoice_number, customer.name),
                    external_reference: Some(format!("Faktura {}", row.invoice_number)),
                    fiscal_year_id: row.fiscal_year_id,
                    paperless_doc_id: None,
                    paperless_doc_title: None,
                    transactions: tx_lines,
                })
                .await?;
            sent_verifier_id = Some(ver.id);
        }

        let updated = sqlx::query_as::<_, InvoiceRow>(
            "UPDATE invoices SET status = 'sent', sent_verifier_id = ?, updated_at = datetime('now') WHERE id = ? RETURNING *",
        )
        .bind(sent_verifier_id)
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        self.hydrate(updated).await
    }

    /// Mark invoice as paid and optionally create the balanced bookkeeping verifier in series KU.
    pub async fn mark_paid(&self, id: i64, payload: MarkInvoicePaidPayload) -> CoreResult<Invoice> {
        let row = sqlx::query_as::<_, InvoiceRow>("SELECT * FROM invoices WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Faktura {} hittades inte", id)))?;

        if row.status == "paid" {
            return Err(CoreError::Validation(
                "Fakturan är redan markerad som betald".to_string(),
            ));
        }
        if row.status == "cancelled" {
            return Err(CoreError::Validation(
                "En makulerad faktura kan inte markeras som betald".to_string(),
            ));
        }

        let paid_date = NaiveDate::parse_from_str(&payload.paid_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt betalningsdatum".to_string()))?;

        let mut paid_verifier_id = row.paid_verifier_id;

        if payload.create_verifier && row.total_ore > 0 && paid_verifier_id.is_none() {
            let customer = CustomerRepository::new(self.pool)
                .get_by_id(row.customer_id)
                .await?;
            let acc_repo = AccountRepository::new(self.pool);
            let bank_num = payload.bank_account_number.unwrap_or(1930);
            let bank_acc = acc_repo
                .get_or_create(bank_num, "Företagskonto/checkkonto/bankkonto")
                .await?;

            let tx_lines = if row.sent_verifier_id.is_some() {
                // Fakturametoden: clear 1510 Kundfordringar -> 1930 Bank
                let ar_acc = acc_repo.get_or_create(1510, "Kundfordringar").await?;
                vec![
                    NewVerifierLine {
                        account_id: bank_acc.id,
                        amount: format_ore_to_sek(row.total_ore),
                        description: Some(format!("Inbetalning faktura #{}", row.invoice_number)),
                    },
                    NewVerifierLine {
                        account_id: ar_acc.id,
                        amount: format_ore_to_sek(-row.total_ore),
                        description: Some(format!("Betald kundfordran #{}", row.invoice_number)),
                    },
                ]
            } else {
                // Kontantmetoden (default Enskild Firma): book 1930 Bank / 300x Sales + 26xx VAT directly
                let mut lines = vec![NewVerifierLine {
                    account_id: bank_acc.id,
                    amount: format_ore_to_sek(row.total_ore),
                    description: Some(format!("Inbetalning faktura #{}", row.invoice_number)),
                }];
                lines.extend(self.build_sales_credit_lines(row.id).await?);
                lines
            };

            let (ver, _) = VerifierRepository::new(self.pool)
                .create_with_transactions(CreateVerifierWithTransactions {
                    series: "KU".to_string(),
                    number: None,
                    transaction_date: paid_date,
                    description: format!(
                        "Betalning kundfaktura #{} — {}",
                        row.invoice_number, customer.name
                    ),
                    external_reference: Some(format!("Faktura {}", row.invoice_number)),
                    fiscal_year_id: None, // Automatically resolve fiscal year by paid_date!
                    paperless_doc_id: None,
                    paperless_doc_title: None,
                    transactions: tx_lines,
                })
                .await?;
            paid_verifier_id = Some(ver.id);
        }

        let updated = sqlx::query_as::<_, InvoiceRow>(
            "UPDATE invoices SET status = 'paid', paid_date = ?, paid_verifier_id = ?, updated_at = datetime('now') WHERE id = ? RETURNING *",
        )
        .bind(&payload.paid_date)
        .bind(paid_verifier_id)
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        self.hydrate(updated).await
    }

    pub async fn cancel(&self, id: i64) -> CoreResult<Invoice> {
        let row = sqlx::query_as::<_, InvoiceRow>("SELECT * FROM invoices WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Faktura {} hittades inte", id)))?;

        if row.status == "paid" {
            return Err(CoreError::Validation(
                "En betald faktura kan inte makuleras — skapa istället ett rättelseverifikat (storno) på verifikatet".to_string(),
            ));
        }

        // If sent under fakturametoden, reverse the sent verifier
        if let Some(vid) = row.sent_verifier_id {
            let _ = VerifierRepository::new(self.pool)
                .reverse_verifier(vid, Some(format!("Makulerad faktura #{}", row.invoice_number)))
                .await;
        }

        let updated = sqlx::query_as::<_, InvoiceRow>(
            "UPDATE invoices SET status = 'cancelled', updated_at = datetime('now') WHERE id = ? RETURNING *",
        )
        .bind(id)
        .fetch_one(self.pool)
        .await?;

        self.hydrate(updated).await
    }

    pub async fn delete_draft(&self, id: i64) -> CoreResult<()> {
        let row = sqlx::query_as::<_, InvoiceRow>("SELECT * FROM invoices WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Faktura {} hittades inte", id)))?;

        if row.status != "draft" {
            return Err(CoreError::Validation(
                "Endast utkast får raderas — makulera skickade fakturor istället".to_string(),
            ));
        }

        sqlx::query("DELETE FROM invoices WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{initialize_database, FiscalYearRepository, TransactionRepository};
    use crate::models::NewFiscalYear;

    #[tokio::test]
    async fn test_invoice_create_and_auto_book_kontantmetoden() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let fy = FiscalYearRepository::new(&pool)
            .create(NewFiscalYear {
                start_date: "2026-01-01".to_string(),
                end_date: "2026-12-31".to_string(),
                description: "Räkenskapsår 2026".to_string(),
                is_active: true,
            })
            .await
            .unwrap();

        let customer = CustomerRepository::new(&pool)
            .create(NewCustomer {
                name: "Acme AB".to_string(),
                org_number: "556123-4567".to_string(),
                email: "ekonomi@acme.se".to_string(),
                phone: String::new(),
                address: "Storgatan 1".to_string(),
                postal_code: "111 22".to_string(),
                city: "Stockholm".to_string(),
                country: "Sverige".to_string(),
                reference: "Anna".to_string(),
                payment_terms_days: 30,
            })
            .await
            .unwrap();

        let inv_repo = InvoiceRepository::new(&pool);
        let inv = inv_repo
            .create(CreateInvoicePayload {
                customer_id: customer.id,
                fiscal_year_id: Some(fy.id),
                invoice_number: None,
                issue_date: "2026-02-01".to_string(),
                due_date: "2026-03-03".to_string(),
                our_reference: "David".to_string(),
                your_reference: "Anna".to_string(),
                notes: "Tack för gott samarbete!".to_string(),
                lines: vec![InvoiceLineInput {
                    description: "Konsultarbete".to_string(),
                    quantity: "10".to_string(),
                    unit: "tim".to_string(),
                    unit_price: "1000.00".to_string(),
                    vat_rate: 25,
                }],
            })
            .await
            .unwrap();

        assert_eq!(inv.invoice_number, 1001);
        assert_eq!(inv.subtotal, 10000.0);
        assert_eq!(inv.vat_total, 2500.0);
        assert_eq!(inv.total, 12500.0);

        let sent = inv_repo.mark_sent(inv.id).await.unwrap();
        assert_eq!(sent.status, "sent");
        assert!(sent.sent_verifier_id.is_none()); // Kontantmetoden books on payment

        let paid = inv_repo
            .mark_paid(
                inv.id,
                MarkInvoicePaidPayload {
                    paid_date: "2026-02-15".to_string(),
                    create_verifier: true,
                    bank_account_number: Some(1930),
                },
            )
            .await
            .unwrap();

        assert_eq!(paid.status, "paid");
        let vid = paid.paid_verifier_id.expect("Verifier should be auto-created");
        let tx_repo = TransactionRepository::new(&pool);
        assert!(tx_repo.validate_verifier_balanced(vid).await.unwrap());
        assert_eq!(tx_repo.list_by_verifier(vid).await.unwrap().len(), 3);
    }
}
