use crate::db::{AccountRepository, TransactionRepository, VerifierRepository};
use crate::models::{
    CreateTemplateFromVerifierPayload, NewVerifierLine, TemplateLineInput, UpsertVerifierTemplate,
    VerifierTemplate, VerifierTemplateLine, VerifierTemplateRow,
};
use crate::money::{format_ore_to_sek, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use sqlx::SqlitePool;

const VALID_MODES: &[&str] = &[
    "total",
    "net_25",
    "vat_25",
    "net_12",
    "vat_12",
    "net_6",
    "vat_6",
    "vat_25_of_total",
    "pct_total",
    "pct_net_25",
    "pct_vat_25",
    "fixed",
    "remainder",
];

/// Parse a share specification like `"2/3"`, `"1/3"`, `"66.67%"`, `"50"`, or `"0.5"` into a ratio (0.0..=1.0+).
fn parse_share_ratio(spec: &str) -> f64 {
    let cleaned = spec.trim().replace(',', ".").replace('%', "");
    if let Some((num_s, den_s)) = cleaned.split_once('/') {
        let num = num_s.trim().parse::<f64>().unwrap_or(0.0);
        let den = den_s.trim().parse::<f64>().unwrap_or(1.0);
        if den > 0.0 && num >= 0.0 {
            return num / den;
        }
        return 0.0;
    }
    let val = cleaned.parse::<f64>().unwrap_or(0.0);
    if val < 0.0 {
        0.0
    } else if val > 1.0 {
        val / 100.0
    } else {
        val
    }
}

pub struct TemplateRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> TemplateRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    async fn hydrate(&self, row: VerifierTemplateRow) -> CoreResult<VerifierTemplate> {
        let lines = sqlx::query_as::<_, VerifierTemplateLine>(
            "SELECT * FROM verifier_template_lines WHERE template_id = ? ORDER BY position ASC, id ASC",
        )
        .bind(row.id)
        .fetch_all(self.pool)
        .await?;

        Ok(VerifierTemplate {
            id: row.id,
            name: row.name,
            description: row.description,
            default_series: row.default_series,
            category: row.category,
            match_keywords: row.match_keywords,
            usage_count: row.usage_count,
            lines,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }

    pub async fn list(&self) -> CoreResult<Vec<VerifierTemplate>> {
        let rows = sqlx::query_as::<_, VerifierTemplateRow>(
            "SELECT * FROM verifier_templates ORDER BY usage_count DESC, name ASC",
        )
        .fetch_all(self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(self.hydrate(r).await?);
        }
        Ok(out)
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<VerifierTemplate> {
        let row = sqlx::query_as::<_, VerifierTemplateRow>(
            "SELECT * FROM verifier_templates WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.pool)
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("Mall {} hittades inte", id)))?;
        self.hydrate(row).await
    }

    fn validate_payload(payload: &UpsertVerifierTemplate) -> CoreResult<()> {
        if payload.name.trim().is_empty() {
            return Err(CoreError::Validation("Mallnamn krävs".to_string()));
        }
        if payload.lines.len() < 2 {
            return Err(CoreError::Validation(
                "En mall måste ha minst två konteringsrader".to_string(),
            ));
        }
        for l in &payload.lines {
            if !(1000..=9999).contains(&l.account_number) {
                return Err(CoreError::Validation(format!(
                    "Ogiltigt kontonummer: {}",
                    l.account_number
                )));
            }
            if l.side != "debit" && l.side != "credit" {
                return Err(CoreError::Validation(format!("Ogiltig sida: {}", l.side)));
            }
            if !VALID_MODES.contains(&l.amount_mode.as_str()) {
                return Err(CoreError::Validation(format!(
                    "Ogiltigt beräkningsläge: {}",
                    l.amount_mode
                )));
            }
        }
        Ok(())
    }

    pub async fn create(&self, payload: UpsertVerifierTemplate) -> CoreResult<VerifierTemplate> {
        Self::validate_payload(&payload)?;
        let mut tx = self.pool.begin().await?;

        let row = sqlx::query_as::<_, VerifierTemplateRow>(
            r#"
            INSERT INTO verifier_templates (name, description, default_series, category, match_keywords)
            VALUES (?, ?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(payload.name.trim())
        .bind(payload.description.trim())
        .bind(payload.default_series.trim())
        .bind(payload.category.trim())
        .bind(payload.match_keywords.trim())
        .fetch_one(&mut *tx)
        .await?;

        for (idx, l) in payload.lines.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO verifier_template_lines (
                    template_id, position, account_number, side, amount_mode, fixed_amount, description
                )
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(row.id)
            .bind(idx as i32)
            .bind(l.account_number)
            .bind(&l.side)
            .bind(&l.amount_mode)
            .bind(l.fixed_amount.trim())
            .bind(l.description.trim())
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        self.hydrate(row).await
    }

    pub async fn update(
        &self,
        id: i64,
        payload: UpsertVerifierTemplate,
    ) -> CoreResult<VerifierTemplate> {
        Self::validate_payload(&payload)?;
        let _ = self.get_by_id(id).await?;
        let mut tx = self.pool.begin().await?;

        let row = sqlx::query_as::<_, VerifierTemplateRow>(
            r#"
            UPDATE verifier_templates
            SET name = ?, description = ?, default_series = ?, category = ?, match_keywords = ?,
                updated_at = datetime('now')
            WHERE id = ?
            RETURNING *
            "#,
        )
        .bind(payload.name.trim())
        .bind(payload.description.trim())
        .bind(payload.default_series.trim())
        .bind(payload.category.trim())
        .bind(payload.match_keywords.trim())
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM verifier_template_lines WHERE template_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        for (idx, l) in payload.lines.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO verifier_template_lines (
                    template_id, position, account_number, side, amount_mode, fixed_amount, description
                )
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(id)
            .bind(idx as i32)
            .bind(l.account_number)
            .bind(&l.side)
            .bind(&l.amount_mode)
            .bind(l.fixed_amount.trim())
            .bind(l.description.trim())
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        self.hydrate(row).await
    }

    pub async fn delete(&self, id: i64) -> CoreResult<()> {
        sqlx::query("DELETE FROM verifier_templates WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    pub async fn increment_usage(&self, id: i64) -> CoreResult<()> {
        sqlx::query("UPDATE verifier_templates SET usage_count = usage_count + 1 WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    /// Create a reusable template directly from an existing booked verifier!
    /// Intelligently detects standard 25%/12%/6% VAT splits unless `keep_fixed_amounts` is set.
    pub async fn create_from_verifier(
        &self,
        verifier_id: i64,
        req: CreateTemplateFromVerifierPayload,
    ) -> CoreResult<VerifierTemplate> {
        let ver = VerifierRepository::new(self.pool).get_by_id(verifier_id).await?;
        let txs = TransactionRepository::new(self.pool)
            .list_by_verifier(verifier_id)
            .await?;
        if txs.len() < 2 {
            return Err(CoreError::Validation(
                "Verifikatet har för få transaktioner för att skapa en mall".to_string(),
            ));
        }

        let acc_repo = AccountRepository::new(self.pool);
        let mut items: Vec<(i32, i64, String)> = Vec::new();
        for t in &txs {
            let acc = acc_repo.get_by_id(t.account_id).await?;
            items.push((
                acc.account_number,
                t.amount_ore(),
                t.description.clone().unwrap_or_default(),
            ));
        }

        let total_debit_ore: i64 = items.iter().filter(|(_, o, _)| *o > 0).map(|(_, o, _)| *o).sum();
        let has_vat_line = items
            .iter()
            .any(|(n, _, _)| (2610..=2649).contains(n));

        let mut lines = Vec::new();
        if req.keep_fixed_amounts {
            for (acc_num, ore, desc) in items {
                lines.push(TemplateLineInput {
                    account_number: acc_num,
                    side: if ore >= 0 { "debit" } else { "credit" }.to_string(),
                    amount_mode: "fixed".to_string(),
                    fixed_amount: format_ore_to_sek(ore.abs()),
                    description: desc,
                });
            }
        } else {
            // Detect VAT ratio if 3-line VAT purchase/sale
            let vat_rate = if has_vat_line && total_debit_ore > 0 {
                let vat_ore = items
                    .iter()
                    .find(|(n, _, _)| (2610..=2649).contains(n))
                    .map(|(_, o, _)| o.abs())
                    .unwrap_or(0);
                let pct = (vat_ore as f64) / (total_debit_ore as f64);
                if (pct - 0.20).abs() < 0.015 {
                    Some(25)
                } else if (pct - (12.0 / 112.0)).abs() < 0.015 {
                    Some(12)
                } else if (pct - (6.0 / 106.0)).abs() < 0.015 {
                    Some(6)
                } else {
                    None
                }
            } else {
                None
            };

            let mut used_remainder = false;
            for (acc_num, ore, desc) in items {
                let side = if ore >= 0 { "debit" } else { "credit" }.to_string();
                let abs_ore = ore.abs();

                let (amount_mode, fixed_amount) = if abs_ore == total_debit_ore {
                    ("total".to_string(), String::new())
                } else if let Some(rate) = vat_rate {
                    let is_vat_acc = (2610..=2649).contains(&acc_num);
                    let mode = match (rate, is_vat_acc) {
                        (25, true) => "vat_25",
                        (25, false) => "net_25",
                        (12, true) => "vat_12",
                        (12, false) => "net_12",
                        (6, true) => "vat_6",
                        (6, false) => "net_6",
                        _ => "total",
                    };
                    (mode.to_string(), String::new())
                } else if !used_remainder {
                    used_remainder = true;
                    ("remainder".to_string(), String::new())
                } else {
                    ("fixed".to_string(), format_ore_to_sek(abs_ore))
                };

                lines.push(TemplateLineInput {
                    account_number: acc_num,
                    side,
                    amount_mode,
                    fixed_amount,
                    description: desc,
                });
            }
        }

        let category = if req.category.trim().is_empty() {
            "inköp".to_string()
        } else {
            req.category
        };

        self.create(UpsertVerifierTemplate {
            name: req.name,
            description: ver.description,
            default_series: ver.series,
            category,
            match_keywords: req.match_keywords,
            lines,
        })
        .await
    }

    /// Evaluate a template with a given total SEK amount into exact öre-balanced NewVerifierLine items.
    pub async fn apply_template(
        &self,
        template: &VerifierTemplate,
        total_sek: &str,
    ) -> CoreResult<Vec<NewVerifierLine>> {
        let total_ore = parse_sek_to_ore(total_sek).unwrap_or(0).abs();
        let acc_repo = AccountRepository::new(self.pool);

        let mut raw_signed: Vec<(i64, Option<i64>, String, bool)> = Vec::new(); // (acc_id, signed_ore, desc, is_debit)
        let mut running_sum_ore: i64 = 0;

        for l in &template.lines {
            let acc = acc_repo
                .get_or_create(l.account_number, &format!("Konto {}", l.account_number))
                .await?;
            let is_debit = l.side == "debit";

            let mag_opt: Option<i64> = match l.amount_mode.as_str() {
                "total" => Some(total_ore),
                "net_25" => Some(((total_ore as f64) / 1.25).round() as i64),
                "vat_25" => {
                    let net = ((total_ore as f64) / 1.25).round() as i64;
                    Some(total_ore - net)
                }
                "net_12" => Some(((total_ore as f64) / 1.12).round() as i64),
                "vat_12" => {
                    let net = ((total_ore as f64) / 1.12).round() as i64;
                    Some(total_ore - net)
                }
                "net_6" => Some(((total_ore as f64) / 1.06).round() as i64),
                "vat_6" => {
                    let net = ((total_ore as f64) / 1.06).round() as i64;
                    Some(total_ore - net)
                }
                "vat_25_of_total" => Some(((total_ore as f64) * 0.25).round() as i64),
                "pct_total" => {
                    let ratio = parse_share_ratio(&l.fixed_amount);
                    Some(((total_ore as f64) * ratio).round() as i64)
                }
                "pct_net_25" => {
                    let ratio = parse_share_ratio(&l.fixed_amount);
                    let share_total = ((total_ore as f64) * ratio).round() as i64;
                    Some(((share_total as f64) / 1.25).round() as i64)
                }
                "pct_vat_25" => {
                    let ratio = parse_share_ratio(&l.fixed_amount);
                    let share_total = ((total_ore as f64) * ratio).round() as i64;
                    let share_net = ((share_total as f64) / 1.25).round() as i64;
                    Some(share_total - share_net)
                }
                "fixed" => Some(parse_sek_to_ore(&l.fixed_amount).unwrap_or(0).abs()),
                "remainder" => None,
                _ => Some(total_ore),
            };

            if let Some(mag) = mag_opt {
                let signed = if is_debit { mag } else { -mag };
                running_sum_ore += signed;
                raw_signed.push((acc.id, Some(signed), l.description.clone(), is_debit));
            } else {
                raw_signed.push((acc.id, None, l.description.clone(), is_debit));
            }
        }

        let mut out = Vec::new();
        for (acc_id, signed_opt, desc, _) in raw_signed {
            let signed = match signed_opt {
                Some(s) => s,
                None => {
                    let rem = -running_sum_ore;
                    running_sum_ore += rem;
                    rem
                }
            };
            out.push(NewVerifierLine {
                account_id: acc_id,
                amount: format_ore_to_sek(signed),
                description: if desc.is_empty() { None } else { Some(desc) },
            });
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::initialize_database;

    #[tokio::test]
    async fn test_seeded_templates_apply_balanced() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let repo = TemplateRepository::new(&pool);
        let templates = repo.list().await.unwrap();
        assert!(templates.len() >= 10);

        for tpl in &templates {
            let lines = repo.apply_template(tpl, "1250.00").await.unwrap();
            let sum_ore: i64 = lines
                .iter()
                .map(|l| parse_sek_to_ore(&l.amount).unwrap())
                .sum();
            assert_eq!(sum_ore, 0, "Template '{}' did not balance!", tpl.name);
        }
    }

    #[tokio::test]
    async fn test_fraction_split_electric_bill_2_thirds() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let repo = TemplateRepository::new(&pool);
        let templates = repo.list().await.unwrap();

        let el_1930 = templates
            .iter()
            .find(|t| t.name.contains("Elräkning (2/3") && t.name.contains("1930"))
            .expect("Seeded 1930 electric template missing");

        // Exact divisible case: 3000.00 kr -> 2000.00 business (1600 net + 400 vat), 1000.00 private (2013), -3000.00 bank (1930)
        let lines = repo.apply_template(el_1930, "3000.00").await.unwrap();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].amount, "1600.00");
        assert_eq!(lines[1].amount, "400.00");
        assert_eq!(lines[2].amount, "1000.00");
        assert_eq!(lines[3].amount, "-3000.00");

        // Non-divisible öre case: 1000.00 kr -> 666.67 business (533.34 net + 133.33 vat), 333.33 private, -1000.00 bank
        let lines_odd = repo.apply_template(el_1930, "1000.00").await.unwrap();
        assert_eq!(lines_odd[0].amount, "533.34");
        assert_eq!(lines_odd[1].amount, "133.33");
        assert_eq!(lines_odd[2].amount, "333.33");
        assert_eq!(lines_odd[3].amount, "-1000.00");
        let sum_ore: i64 = lines_odd
            .iter()
            .map(|l| parse_sek_to_ore(&l.amount).unwrap())
            .sum();
        assert_eq!(sum_ore, 0);

        // Private-paid 2018 template: 3000.00 kr -> 1600.00 (5020) + 400.00 (2641) - 2000.00 (2018)
        let el_2018 = templates
            .iter()
            .find(|t| t.name.contains("Elräkning (2/3") && t.name.contains("2018"))
            .expect("Seeded 2018 electric template missing");
        let lines_priv = repo.apply_template(el_2018, "3000.00").await.unwrap();
        assert_eq!(lines_priv.len(), 3);
        assert_eq!(lines_priv[0].amount, "1600.00");
        assert_eq!(lines_priv[1].amount, "400.00");
        assert_eq!(lines_priv[2].amount, "-2000.00");
    }
}
