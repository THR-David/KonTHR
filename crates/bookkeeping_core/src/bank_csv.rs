use crate::money::parse_sek_to_ore;
use chrono::NaiveDate;

#[derive(Debug, Clone)]
pub struct ParsedBankRow {
    pub booking_date: String,
    pub description: String,
    pub amount_ore: i64,
    pub balance_ore: Option<i64>,
    pub reference: String,
}

fn decode_csv_bytes(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return utf8.to_string();
    }
    // Fallback to Windows-1252 / ISO-8859-1 (common in Swedbank / Handelsbanken CSV exports)
    bytes.iter().map(|&b| b as char).collect()
}

fn split_csv_line(line: &str, delim: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == delim && !in_quotes {
            fields.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

fn normalize_date(s: &str) -> Option<String> {
    let clean = s.trim();
    if clean.len() == 10 && NaiveDate::parse_from_str(clean, "%Y-%m-%d").is_ok() {
        return Some(clean.to_string());
    }
    if clean.len() == 8 && clean.chars().all(|c| c.is_ascii_digit()) {
        let iso = format!("{}-{}-{}", &clean[0..4], &clean[4..6], &clean[6..8]);
        if NaiveDate::parse_from_str(&iso, "%Y-%m-%d").is_ok() {
            return Some(iso);
        }
    }
    if clean.len() == 8 && clean.chars().nth(2) == Some('-') && clean.chars().nth(5) == Some('-') {
        let iso = format!("20{}", clean);
        if NaiveDate::parse_from_str(&iso, "%Y-%m-%d").is_ok() {
            return Some(iso);
        }
    }
    // Slash format YYYY/MM/DD
    if clean.len() == 10 && clean.contains('/') {
        let iso = clean.replace('/', "-");
        if NaiveDate::parse_from_str(&iso, "%Y-%m-%d").is_ok() {
            return Some(iso);
        }
    }
    None
}

fn parse_bank_amount(s: &str) -> Option<i64> {
    let cleaned = s
        .trim()
        .replace('\u{00A0}', "")
        .replace(' ', "")
        .replace("SEK", "")
        .replace("kr", "")
        .replace("KR", "");
    if cleaned.is_empty() {
        return None;
    }
    parse_sek_to_ore(&cleaned).ok()
}

/// Auto-detect and parse Swedish bank CSV exports (Swedbank, Handelsbanken, SEB, Nordea, Länsförsäkringar, Skandia, etc.)
pub fn parse_swedish_bank_csv(bytes: &[u8]) -> Result<Vec<ParsedBankRow>, String> {
    let text = decode_csv_bytes(bytes);
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .collect();

    if lines.len() < 2 {
        return Err("CSV-filen verkar vara tom eller har för få rader".to_string());
    }

    // Locate header row (Swedish banks sometimes have 1-4 metadata lines before the actual header)
    let mut header_idx = None;
    let mut delim = ';';
    let mut col_date = None;
    let mut col_desc = None;
    let mut col_amount = None;
    let mut col_balance = None;
    let mut col_ref = None;

    for (idx, line) in lines.iter().enumerate().take(15) {
        let candidate_delim = if line.matches(';').count() >= line.matches(',').count()
            && line.matches(';').count() > 0
        {
            ';'
        } else if line.matches('\t').count() > 1 {
            '\t'
        } else {
            ','
        };
        let cols: Vec<String> = split_csv_line(line, candidate_delim)
            .into_iter()
            .map(|c| c.to_lowercase())
            .collect();

        let d_col = cols.iter().position(|c| {
            c.contains("bokföringsdag")
                || c.contains("bokföringsdatum")
                || c.contains("transaktionsdag")
                || c.contains("transaktionsdatum")
                || c.contains("reskontradatum")
                || c == "datum"
                || c == "date"
        });
        let a_col = cols
            .iter()
            .position(|c| c == "belopp" || c.contains("belopp") || c == "amount");

        if let (Some(dc), Some(ac)) = (d_col, a_col) {
            header_idx = Some(idx);
            delim = candidate_delim;
            col_date = Some(dc);
            col_amount = Some(ac);
            col_desc = cols.iter().position(|c| {
                c.contains("beskrivning")
                    || c == "text"
                    || c.contains("rubrik")
                    || c.contains("meddelande")
                    || c.contains("mottagare")
                    || c.contains("description")
            });
            col_balance = cols
                .iter()
                .position(|c| c.contains("saldo") || c == "balance");
            col_ref = cols
                .iter()
                .position(|c| c.contains("referens") || c.contains("ocr") || c == "reference");
            break;
        }
    }

    let (h_idx, dc, ac) = match (header_idx, col_date, col_amount) {
        (Some(h), Some(d), Some(a)) => (h, d, a),
        _ => {
            return Err(
                "Kunde inte identifiera kolumner (behöver minst Datum/Bokföringsdag och Belopp)"
                    .to_string(),
            );
        }
    };

    let mut rows = Vec::new();
    for line in &lines[h_idx + 1..] {
        let fields = split_csv_line(line, delim);
        if fields.len() <= dc || fields.len() <= ac {
            continue;
        }
        let Some(date) = normalize_date(&fields[dc]) else {
            continue;
        };
        let Some(amount_ore) = parse_bank_amount(&fields[ac]) else {
            continue;
        };
        if amount_ore == 0 {
            continue;
        }

        let description = col_desc
            .and_then(|i| fields.get(i))
            .cloned()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Banktransaktion".to_string());

        let balance_ore = col_balance
            .and_then(|i| fields.get(i))
            .and_then(|s| parse_bank_amount(s));

        let reference = col_ref
            .and_then(|i| fields.get(i))
            .cloned()
            .unwrap_or_default();

        rows.push(ParsedBankRow {
            booking_date: date,
            description,
            amount_ore,
            balance_ore,
            reference,
        });
    }

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_swedbank_csv() {
        let csv = "\
Transaktioner Företagskonto\r\n\
Radnr;Clearingnummer;Kontonummer;Produkt;Valuta;Bokföringsdag;Transaktionsdag;Valutadag;Referens;Beskrivning;Belopp;Bokfört saldo\r\n\
1;8105;123456;Företagskonto;SEK;2026-02-10;2026-02-09;2026-02-10;REF1;CIRCLE K SVERIGE;-850,00;24 150,00\r\n\
2;8105;123456;Företagskonto;SEK;2026-02-12;2026-02-12;2026-02-12;BG1001;KUND AB;12 500,00;36 650,00\r\n";

        let rows = parse_swedish_bank_csv(csv.as_bytes()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].booking_date, "2026-02-10");
        assert_eq!(rows[0].description, "CIRCLE K SVERIGE");
        assert_eq!(rows[0].amount_ore, -85000);
        assert_eq!(rows[0].balance_ore, Some(2415000));
        assert_eq!(rows[1].amount_ore, 1250000);
    }
}
