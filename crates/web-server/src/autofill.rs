use crate::paperless::PaperlessFullDocument;
use bookkeeping_core::db::{AccountRepository, TemplateRepository};
use bookkeeping_core::models::{NewVerifierLine, VerifierTemplate};
use bookkeeping_core::money::{format_ore_to_sek, parse_sek_to_ore};
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutofillSuggestion {
    pub series: String,
    pub transaction_date: String,
    pub description: String,
    pub external_reference: Option<String>,
    pub detected_total: Option<String>,
    pub detected_vat_rate: Option<i32>,
    pub matched_template_id: Option<i64>,
    pub matched_template_name: Option<String>,
    pub match_reason: String,
    pub confidence: String, // "high" | "medium" | "low"
    pub lines: Vec<NewVerifierLine>,
}

/// Extract Swedish numeric amounts like "1 234,50", "677.50", "450:-", "12 500,00" from a line.
fn extract_amounts_from_line(line: &str) -> Vec<i64> {
    let mut results = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        if chars[i].is_ascii_digit() {
            let start = i;
            let mut buf = String::new();
            let mut has_decimal = false;
            let mut saw_kronor_dash = false;

            while i < n {
                let c = chars[i];
                if c.is_ascii_digit() {
                    buf.push(c);
                    i += 1;
                } else if (c == ' ' || c == '\u{00A0}')
                    && !has_decimal
                    && i + 3 < n
                    && chars[i + 1].is_ascii_digit()
                    && chars[i + 2].is_ascii_digit()
                    && chars[i + 3].is_ascii_digit()
                    && (i + 4 == n || !chars[i + 4].is_ascii_digit())
                {
                    // Swedish thousands separator (e.g. "1 234")
                    i += 1;
                } else if (c == ',' || c == '.') && !has_decimal && i + 1 < n && chars[i + 1].is_ascii_digit() {
                    // Check if followed by 1 or 2 digits (not a date like 2025.01.02 or 3-digit thousand separator)
                    let mut d_count = 0;
                    while i + 1 + d_count < n && chars[i + 1 + d_count].is_ascii_digit() {
                        d_count += 1;
                    }
                    if d_count == 1 || d_count == 2 {
                        has_decimal = true;
                        buf.push('.');
                        i += 1;
                    } else if d_count == 3 && c == '.' {
                        // Thousand separator like 1.250
                        i += 1;
                    } else {
                        break;
                    }
                } else if c == ':' && i + 1 < n && chars[i + 1] == '-' {
                    saw_kronor_dash = true;
                    i += 2;
                    break;
                } else {
                    break;
                }
            }

            // Skip dates (2025-01-01) and org numbers (556123-4567) and pure years (2024/2025/2026)
            let prev_is_dash = start > 0 && chars[start - 1] == '-';
            let next_is_dash = i < n && chars[i] == '-' && !saw_kronor_dash;
            if prev_is_dash || next_is_dash {
                continue;
            }
            if !has_decimal && !saw_kronor_dash {
                // Only accept plain integers if line mentions kr/sek or total keyword and not a 4-digit year
                let lower = line.to_lowercase();
                let mentions_currency = lower.contains("kr") || lower.contains("sek");
                let is_year = buf.len() == 4 && (buf.starts_with("20") || buf.starts_with("19"));
                if !mentions_currency || is_year || buf.len() > 7 {
                    continue;
                }
            }

            if let Ok(ore) = parse_sek_to_ore(&buf) {
                if ore > 0 && ore <= 500_000_000 {
                    results.push(ore);
                }
            }
        } else {
            i += 1;
        }
    }

    results
}

fn extract_total_ore(ocr: &str) -> Option<i64> {
    let high_priority_keywords = [
        "att betala",
        "belopp att betala",
        "summa att betala",
        "totalt inkl",
        "total inkl",
        "totalt att betala",
        "totalsumma",
        "totalt sek",
        "totalt kr",
        "total sek",
        "total amount",
        "amount due",
    ];
    let medium_priority_keywords = [
        "totalt",
        "total",
        "summa",
        "kortköp",
        "kontokort",
        "betalt",
        "swish",
        "mastercard",
        "visa",
    ];

    let lines: Vec<&str> = ocr.lines().collect();

    // Pass 1: High-priority Swedish total phrases (check same line or immediately following line)
    for (idx, line) in lines.iter().enumerate() {
        let lower = line.to_lowercase();
        if high_priority_keywords.iter().any(|k| lower.contains(k)) {
            let mut amts = extract_amounts_from_line(line);
            if amts.is_empty() && idx + 1 < lines.len() {
                amts = extract_amounts_from_line(lines[idx + 1]);
            }
            if let Some(&amt) = amts.last() {
                return Some(amt);
            }
        }
    }

    // Pass 2: Medium-priority keywords (pick last matching line, since receipt totals are at bottom)
    for (idx, line) in lines.iter().enumerate().rev() {
        let lower = line.to_lowercase();
        if lower.contains("exkl") || lower.contains("netto") || lower.contains("moms") {
            continue;
        }
        if medium_priority_keywords.iter().any(|k| lower.contains(k)) {
            let mut amts = extract_amounts_from_line(line);
            if amts.is_empty() && idx + 1 < lines.len() {
                amts = extract_amounts_from_line(lines[idx + 1]);
            }
            if let Some(&amt) = amts.last() {
                return Some(amt);
            }
        }
    }

    // Pass 3: Fallback — largest decimal amount on receipt
    let mut best: Option<i64> = None;
    for line in &lines {
        for amt in extract_amounts_from_line(line) {
            if best.map(|b| amt > b).unwrap_or(true) {
                best = Some(amt);
            }
        }
    }
    best
}

fn extract_vat_rate(ocr: &str, total_ore: Option<i64>) -> Option<i32> {
    let lower = ocr.to_lowercase();

    // Check explicit Swedish VAT mentions
    if lower.contains("momsfri") || lower.contains("0% moms") || lower.contains("moms 0%") {
        return Some(0);
    }

    // Try to calculate from "varav moms" / "moms:" amount if total is known
    if let Some(tot) = total_ore {
        for line in ocr.lines() {
            let l = line.to_lowercase();
            if l.contains("varav moms") || l.contains("moms totalt") || (l.starts_with("moms") && !l.contains("momsreg")) {
                if let Some(&vat_ore) = extract_amounts_from_line(line).last() {
                    if vat_ore > 0 && vat_ore < tot {
                        let ratio = (vat_ore as f64) / (tot as f64);
                        if (ratio - 0.20).abs() < 0.015 {
                            return Some(25);
                        } else if (ratio - (12.0 / 112.0)).abs() < 0.015 {
                            return Some(12);
                        } else if (ratio - (6.0 / 106.0)).abs() < 0.015 {
                            return Some(6);
                        }
                    }
                }
            }
        }
    }

    if lower.contains("25%") || lower.contains("25,00%") || lower.contains("moms 25") {
        return Some(25);
    }
    if lower.contains("12%") || lower.contains("12,00%") || lower.contains("moms 12") {
        return Some(12);
    }
    if lower.contains("6%") || lower.contains("6,00%") || lower.contains("moms 6") {
        return Some(6);
    }
    if lower.contains("reverse charge") || lower.contains("omvänd skattskyldighet") {
        return Some(25);
    }

    None
}

fn extract_reference(ocr: &str) -> Option<String> {
    let keys = [
        "fakturanummer",
        "fakturanr",
        "faktura nr",
        "invoice no",
        "invoice number",
        "ocr-nummer",
        "ocr:",
        "kvittonr",
    ];
    for line in ocr.lines() {
        let lower = line.to_lowercase();
        for key in &keys {
            if let Some(pos) = lower.find(key) {
                let rest = &line[pos + key.len()..];
                let cleaned = rest.trim_start_matches(|c: char| c == ':' || c == '#' || c == '.' || c.is_whitespace());
                let token: String = cleaned
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '/')
                    .collect();
                if token.len() >= 3 && token.len() <= 32 && token.chars().any(|c| c.is_ascii_digit()) {
                    return Some(token);
                }
            }
        }
    }
    None
}

fn extract_date_from_ocr(ocr: &str) -> Option<String> {
    // Look for YYYY-MM-DD inside OCR text
    let bytes = ocr.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    for i in 0..=bytes.len() - 10 {
        let slice = &bytes[i..i + 10];
        if slice[0] == b'2'
            && slice[1] == b'0'
            && slice[2].is_ascii_digit()
            && slice[3].is_ascii_digit()
            && slice[4] == b'-'
            && slice[5].is_ascii_digit()
            && slice[6].is_ascii_digit()
            && slice[7] == b'-'
            && slice[8].is_ascii_digit()
            && slice[9].is_ascii_digit()
        {
            if let Ok(s) = std::str::from_utf8(slice) {
                if chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

/// Word-boundary aware substring search (Unicode-safe):
/// Prevents e.g. keyword "ränta" from matching "dröjsmålsränta" or "tre" matching "street".
fn contains_word(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let pos = start + rel;
        let end = pos + needle.len();
        let before_ok = haystack[..pos]
            .chars()
            .next_back()
            .map(|c| !c.is_alphabetic())
            .unwrap_or(true);
        let after_ok = haystack[end..]
            .chars()
            .next()
            .map(|c| !c.is_alphabetic())
            .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        if let Some(ch) = haystack[pos..].chars().next() {
            start = pos + ch.len_utf8();
        } else {
            break;
        }
    }
    false
}

fn match_best_template<'a>(
    templates: &'a [VerifierTemplate],
    header_lower: &str,
    body_lower: &str,
) -> Option<(&'a VerifierTemplate, String)> {
    let mut best: Option<(&VerifierTemplate, usize, String)> = None;

    for tpl in templates {
        let mut score = 0usize;
        let mut matched_kw = String::new();

        for raw_kw in tpl.match_keywords.split(',') {
            let kw = raw_kw.trim().to_lowercase();
            if kw.len() < 2 {
                continue;
            }
            if contains_word(header_lower, &kw) {
                let pts = kw.len() + 100;
                if pts > score {
                    score = pts;
                    matched_kw = raw_kw.trim().to_string();
                }
            } else if contains_word(body_lower, &kw) {
                let pts = kw.len() + 10;
                if pts > score {
                    score = pts;
                    matched_kw = raw_kw.trim().to_string();
                }
            }
        }

        if score > 0 {
            if best.as_ref().map(|(_, s, _)| score > *s).unwrap_or(true) {
                best = Some((tpl, score, matched_kw));
            }
        }
    }

    best.map(|(tpl, _, kw)| (tpl, kw))
}

/// Generate a complete, balanced bookkeeping suggestion from a Paperless-ngx document
/// using OCR parsing, custom template keyword matching, and your past booking history.
pub async fn suggest_verifier_from_paperless(
    pool: &SqlitePool,
    doc: &PaperlessFullDocument,
) -> anyhow::Result<AutofillSuggestion> {
    let total_ore = extract_total_ore(&doc.content);
    let total_str = total_ore.map(format_ore_to_sek);
    let vat_rate = extract_vat_rate(&doc.content, total_ore);
    let external_reference = extract_reference(&doc.content);

    let transaction_date = if doc.created_date.len() == 10 {
        doc.created_date.clone()
    } else {
        extract_date_from_ocr(&doc.content)
            .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string())
    };

    let description = match &doc.correspondent_name {
        Some(corr) if !corr.trim().is_empty() && !doc.title.to_lowercase().contains(&corr.to_lowercase()) => {
            format!("{} — {}", corr.trim(), doc.title.trim())
        }
        _ => doc.title.trim().to_string(),
    };

    let header_lower = format!(
        "{} {} {}",
        doc.correspondent_name.as_deref().unwrap_or(""),
        doc.title,
        doc.tag_names.join(" ")
    )
    .to_lowercase();
    let body_lower = doc.content.to_lowercase();

    let tpl_repo = TemplateRepository::new(pool);
    let templates = tpl_repo.list().await?;

    // 1. Try matching user's custom templates via match_keywords (word-boundary + header priority)
    if let Some((tpl, matched_kw)) = match_best_template(&templates, &header_lower, &body_lower) {
        let lines = if let Some(ref tot) = total_str {
            tpl_repo.apply_template(tpl, tot).await?
        } else {
            // Still populate the template accounts with empty/0 amounts so user only types the total!
            tpl_repo.apply_template(tpl, "0.00").await?
        };
        let reason = match &total_str {
            Some(tot) => format!(
                "Matchade mall '{}' (nyckelord '{}') och hittade belopp {} kr",
                tpl.name, matched_kw, tot
            ),
            None => format!(
                "Matchade mall '{}' (nyckelord '{}') — fyll i belopp",
                tpl.name, matched_kw
            ),
        };

        return Ok(AutofillSuggestion {
            series: tpl.default_series.clone(),
            transaction_date,
            description,
            external_reference,
            detected_total: total_str,
            detected_vat_rate: vat_rate,
            matched_template_id: Some(tpl.id),
            matched_template_name: Some(tpl.name.clone()),
            match_reason: reason,
            confidence: if total_ore.is_some() { "high" } else { "medium" }.to_string(),
            lines,
        });
    }

    // 2. Try learning from your past verifiers for the same correspondent/supplier
    if let Some(ref corr) = doc.correspondent_name {
        let corr_clean = corr.trim();
        if corr_clean.len() >= 3 {
            let pattern = format!("%{}%", corr_clean);
            let past_ver: Option<(i64, String, i32, String)> = sqlx::query_as(
                "SELECT id, series, number, description FROM verifiers WHERE LOWER(description) LIKE LOWER(?) ORDER BY transaction_date DESC LIMIT 1",
            )
            .bind(&pattern)
            .fetch_optional(pool)
            .await?;

            if let Some((past_id, past_series, past_num, _)) = past_ver {
                let past_txs: Vec<(i64, i32, String)> = sqlx::query_as(
                    r#"
                    SELECT t.account_id, a.account_number, t.amount
                    FROM transactions t
                    JOIN accounts a ON a.id = t.account_id
                    WHERE t.verifier_id = ?
                    ORDER BY t.id
                    "#,
                )
                .bind(past_id)
                .fetch_all(pool)
                .await?;

                if past_txs.len() >= 2 {
                    if let Some(tot_ore) = total_ore {
                        // Reuse the exact expense/payment/VAT accounts from the historical verifier
                        let expense_acc = past_txs
                            .iter()
                            .find(|(_, num, amt)| *num >= 4000 && parse_sek_to_ore(amt).unwrap_or(0) > 0);
                        let vat_acc = past_txs
                            .iter()
                            .find(|(_, num, _)| (2640..=2649).contains(num));
                        let pay_acc = past_txs
                            .iter()
                            .find(|(_, num, amt)| (*num == 1930 || *num == 2010 || *num == 2018) && parse_sek_to_ore(amt).unwrap_or(0) < 0);

                        if let (Some((exp_id, _, _)), Some((pay_id, _, _))) = (expense_acc, pay_acc) {
                            let eff_rate = vat_rate.unwrap_or(if vat_acc.is_some() { 25 } else { 0 });
                            let mut lines = Vec::new();
                            if eff_rate > 0 {
                                if let Some((vat_id, _, _)) = vat_acc {
                                    let net = ((tot_ore as f64) / (1.0 + (eff_rate as f64) / 100.0)).round() as i64;
                                    let vat = tot_ore - net;
                                    lines.push(NewVerifierLine {
                                        account_id: *exp_id,
                                        amount: format_ore_to_sek(net),
                                        description: Some("Kostnad exkl. moms".to_string()),
                                    });
                                    lines.push(NewVerifierLine {
                                        account_id: *vat_id,
                                        amount: format_ore_to_sek(vat),
                                        description: Some(format!("Ingående moms {}%", eff_rate)),
                                    });
                                    lines.push(NewVerifierLine {
                                        account_id: *pay_id,
                                        amount: format_ore_to_sek(-tot_ore),
                                        description: Some("Betalning".to_string()),
                                    });
                                }
                            }
                            if lines.is_empty() {
                                lines.push(NewVerifierLine {
                                    account_id: *exp_id,
                                    amount: format_ore_to_sek(tot_ore),
                                    description: None,
                                });
                                lines.push(NewVerifierLine {
                                    account_id: *pay_id,
                                    amount: format_ore_to_sek(-tot_ore),
                                    description: None,
                                });
                            }

                            return Ok(AutofillSuggestion {
                                series: past_series.clone(),
                                transaction_date,
                                description,
                                external_reference,
                                detected_total: total_str.clone(),
                                detected_vat_rate: Some(eff_rate),
                                matched_template_id: None,
                                matched_template_name: None,
                                match_reason: format!(
                                    "Lärde konton från tidigare verifikat {}{} ({}) · belopp {} kr",
                                    past_series,
                                    past_num,
                                    corr_clean,
                                    total_str.as_deref().unwrap_or("0.00")
                                ),
                                confidence: "high".to_string(),
                                lines,
                            });
                        }
                    }
                }
            }
        }
    }

    // 3. Fallback: Smart Swedish default based on OCR total + detected VAT rate
    let acc_repo = AccountRepository::new(pool);
    let bank = acc_repo
        .get_or_create(1930, "Företagskonto/checkkonto/bankkonto")
        .await?;
    let exp = acc_repo
        .get_or_create(5400, "Förbrukningsinventarier och förbrukningsmaterial")
        .await?;
    let vat_acc = acc_repo
        .get_or_create(2641, "Debiterad ingående moms")
        .await?;

    let eff_rate = vat_rate.unwrap_or(25);
    let mut lines = Vec::new();
    if let Some(tot_ore) = total_ore {
        if eff_rate > 0 {
            let net = ((tot_ore as f64) / (1.0 + (eff_rate as f64) / 100.0)).round() as i64;
            let vat = tot_ore - net;
            lines.push(NewVerifierLine {
                account_id: exp.id,
                amount: format_ore_to_sek(net),
                description: Some("Kostnad exkl. moms".to_string()),
            });
            lines.push(NewVerifierLine {
                account_id: vat_acc.id,
                amount: format_ore_to_sek(vat),
                description: Some(format!("Ingående moms {}%", eff_rate)),
            });
            lines.push(NewVerifierLine {
                account_id: bank.id,
                amount: format_ore_to_sek(-tot_ore),
                description: Some("Betalning företagskonto".to_string()),
            });
        } else {
            lines.push(NewVerifierLine {
                account_id: exp.id,
                amount: format_ore_to_sek(tot_ore),
                description: Some("Kostnad (momsfri)".to_string()),
            });
            lines.push(NewVerifierLine {
                account_id: bank.id,
                amount: format_ore_to_sek(-tot_ore),
                description: Some("Betalning företagskonto".to_string()),
            });
        }
    }

    let reason = match &total_str {
        Some(tot) => format!(
            "OCR hittade total {} kr ({}% moms) — kontrollera kostnadskonto",
            tot, eff_rate
        ),
        None => "Kunde inte läsa ut totalbelopp ur OCR-text — välj mall och ange belopp".to_string(),
    };

    Ok(AutofillSuggestion {
        series: "A".to_string(),
        transaction_date,
        description,
        external_reference,
        detected_total: total_str,
        detected_vat_rate: Some(eff_rate),
        matched_template_id: None,
        matched_template_name: None,
        match_reason: reason,
        confidence: if total_ore.is_some() { "medium" } else { "low" }.to_string(),
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swedish_receipt_ocr_extraction() {
        let ocr = "\
            CIRCLE K SVERIGE AB\n\
            Kvittonr: CK-99281\n\
            Datum: 2026-03-14\n\
            Diesel Miles 42,50 L\n\
            Summa exkl. moms: 680,00 kr\n\
            Varav moms 25%: 170,00 kr\n\
            Att betala: 850,00 SEK\n\
        ";
        let total = extract_total_ore(ocr);
        assert_eq!(total, Some(85000));
        assert_eq!(extract_vat_rate(ocr, total), Some(25));
        assert_eq!(extract_reference(ocr).as_deref(), Some("CK-99281"));
        assert_eq!(extract_date_from_ocr(ocr).as_deref(), Some("2026-03-14"));
    }

    #[test]
    fn test_swedish_thousands_and_kronor_dash() {
        let ocr = "Fakturanummer: 2026-441\nTotalt inkl. moms 12 500,00 kr\nMoms 25%: 2 500,00 kr";
        assert_eq!(extract_total_ore(ocr), Some(1250000));
        assert_eq!(extract_reference(ocr).as_deref(), Some("2026-441"));
    }

    #[test]
    fn test_word_boundary_prevents_false_keyword_matches() {
        assert!(!contains_word(
            "vid försenad betalning debiteras dröjsmålsränta enligt räntelagen",
            "ränta"
        ));
        assert!(!contains_word("storgatan street 12", "tre"));
        assert!(contains_word("faktura från olssons frö ab", "olssons frö"));
        assert!(contains_word("låneränta 4,5% för perioden", "låneränta"));
    }
}
