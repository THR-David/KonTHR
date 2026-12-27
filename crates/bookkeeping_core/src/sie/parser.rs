use crate::sie::encoding::decode_sie_bytes;
use crate::CoreResult;

#[derive(Debug, Clone)]
pub struct SieDocument {
    pub program: Option<String>,
    pub format: Option<String>,
    pub gen_date: Option<String>,
    pub sie_type: Option<i32>,
    pub company_name: Option<String>,
    pub org_number: Option<String>,
    pub address: Option<String>,
    pub postal_city: Option<String>,
    pub fiscal_years: Vec<SieFiscalYear>,
    pub chart_type: Option<String>,
    pub currency: Option<String>,
    pub accounts: Vec<SieAccount>,
    pub opening_balances: Vec<SieBalance>,
    pub closing_balances: Vec<SieBalance>,
    pub results: Vec<SieBalance>,
    pub verifiers: Vec<SieVerifier>,
}

#[derive(Debug, Clone)]
pub struct SieFiscalYear {
    pub index: i32, // 0 = current, -1 = previous
    pub start_date: String,
    pub end_date: String,
}

#[derive(Debug, Clone)]
pub struct SieAccount {
    pub account_number: i32,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct SieBalance {
    pub year_index: i32,
    pub account_number: i32,
    pub amount: String,
}

#[derive(Debug, Clone)]
pub struct SieVerifier {
    pub series: String,
    pub number: i32,
    pub transaction_date: String,
    pub description: String,
    pub registration_date: Option<String>,
    pub transactions: Vec<SieTransaction>,
}

#[derive(Debug, Clone)]
pub struct SieTransaction {
    pub account_number: i32,
    pub amount: String,
    pub transaction_date: Option<String>,
    pub description: Option<String>,
}

/// Tokenize a single SIE line into fields, respecting `"quoted strings"` (with `\"` escapes)
/// and `{dimension object lists}` as single tokens.
pub fn tokenize_sie_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();

    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }

        if c == '"' {
            chars.next(); // consume opening quote
            let mut buf = String::new();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    if let Some(next_ch) = chars.next() {
                        buf.push(next_ch);
                    }
                } else if ch == '"' {
                    break;
                } else {
                    buf.push(ch);
                }
            }
            tokens.push(buf);
        } else if c == '{' {
            chars.next(); // consume '{'
            let mut buf = String::from("{");
            while let Some(ch) = chars.next() {
                buf.push(ch);
                if ch == '}' {
                    break;
                }
            }
            tokens.push(buf);
        } else {
            let mut buf = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() {
                    break;
                }
                buf.push(ch);
                chars.next();
            }
            tokens.push(buf);
        }
    }

    tokens
}

fn format_sie_date(s: &str) -> Option<String> {
    let clean = s.trim();
    if clean.len() == 8 && clean.chars().all(|c| c.is_ascii_digit()) {
        Some(format!("{}-{}-{}", &clean[0..4], &clean[4..6], &clean[6..8]))
    } else if clean.len() == 10 && clean.chars().nth(4) == Some('-') {
        Some(clean.to_string())
    } else {
        None
    }
}

/// Parse SIE4 file content (supports PC8/CP437 and UTF-8)
pub fn parse_sie4(content: &[u8]) -> CoreResult<SieDocument> {
    let content_str = decode_sie_bytes(content);

    let mut sie = SieDocument {
        program: None,
        format: None,
        gen_date: None,
        sie_type: None,
        company_name: None,
        org_number: None,
        address: None,
        postal_city: None,
        fiscal_years: Vec::new(),
        chart_type: None,
        currency: None,
        accounts: Vec::new(),
        opening_balances: Vec::new(),
        closing_balances: Vec::new(),
        results: Vec::new(),
        verifiers: Vec::new(),
    };

    let mut lines = content_str.lines().peekable();

    while let Some(raw_line) = lines.next() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }

        let tokens = tokenize_sie_line(line);
        if tokens.is_empty() {
            continue;
        }

        match tokens[0].as_str() {
            "#PROGRAM" => {
                if tokens.len() >= 2 {
                    sie.program = Some(tokens[1].clone());
                }
            }
            "#FORMAT" => {
                if tokens.len() >= 2 {
                    sie.format = Some(tokens[1].clone());
                }
            }
            "#GEN" => {
                if tokens.len() >= 2 {
                    sie.gen_date = Some(tokens[1].clone());
                }
            }
            "#SIETYP" => {
                if tokens.len() >= 2 {
                    sie.sie_type = tokens[1].parse().ok();
                }
            }
            "#FNAMN" => {
                if tokens.len() >= 2 {
                    sie.company_name = Some(tokens[1].clone());
                }
            }
            "#ORGNR" => {
                if tokens.len() >= 2 {
                    sie.org_number = Some(tokens[1].clone());
                }
            }
            "#ADRESS" => {
                // #ADRESS "Kontakt" "Utdelningsadress" "Postadress" "Telefon"
                if tokens.len() >= 3 && !tokens[2].is_empty() {
                    sie.address = Some(tokens[2].clone());
                }
                if tokens.len() >= 4 && !tokens[3].is_empty() {
                    sie.postal_city = Some(tokens[3].clone());
                }
            }
            "#RAR" => {
                if tokens.len() >= 4 {
                    if let (Ok(index), Some(start_date), Some(end_date)) = (
                        tokens[1].parse::<i32>(),
                        format_sie_date(&tokens[2]),
                        format_sie_date(&tokens[3]),
                    ) {
                        sie.fiscal_years.push(SieFiscalYear {
                            index,
                            start_date,
                            end_date,
                        });
                    }
                }
            }
            "#KPTYP" => {
                if tokens.len() >= 2 {
                    sie.chart_type = Some(tokens[1].clone());
                }
            }
            "#VALUTA" => {
                if tokens.len() >= 2 {
                    sie.currency = Some(tokens[1].clone());
                }
            }
            "#KONTO" => {
                if tokens.len() >= 3 {
                    if let Ok(account_number) = tokens[1].parse::<i32>() {
                        sie.accounts.push(SieAccount {
                            account_number,
                            name: tokens[2].clone(),
                        });
                    }
                }
            }
            "#IB" => {
                // #IB year_idx account_number amount [quantity]
                if tokens.len() >= 4 {
                    if let (Ok(year_index), Ok(account_number)) =
                        (tokens[1].parse::<i32>(), tokens[2].parse::<i32>())
                    {
                        sie.opening_balances.push(SieBalance {
                            year_index,
                            account_number,
                            amount: tokens[3].replace(',', "."),
                        });
                    }
                }
            }
            "#UB" => {
                if tokens.len() >= 4 {
                    if let (Ok(year_index), Ok(account_number)) =
                        (tokens[1].parse::<i32>(), tokens[2].parse::<i32>())
                    {
                        sie.closing_balances.push(SieBalance {
                            year_index,
                            account_number,
                            amount: tokens[3].replace(',', "."),
                        });
                    }
                }
            }
            "#RES" => {
                if tokens.len() >= 4 {
                    if let (Ok(year_index), Ok(account_number)) =
                        (tokens[1].parse::<i32>(), tokens[2].parse::<i32>())
                    {
                        sie.results.push(SieBalance {
                            year_index,
                            account_number,
                            amount: tokens[3].replace(',', "."),
                        });
                    }
                }
            }
            "#VER" => {
                if let Some(verifier) = parse_verifier(&tokens, &mut lines) {
                    sie.verifiers.push(verifier);
                }
            }
            _ => {}
        }
    }

    Ok(sie)
}

fn parse_verifier<'a, I>(
    tokens: &[String],
    lines: &mut std::iter::Peekable<I>,
) -> Option<SieVerifier>
where
    I: Iterator<Item = &'a str>,
{
    // SIE4 syntax: #VER series verno verdate [vertext] [regdate] [sign]
    if tokens.len() < 4 {
        return None;
    }

    let series = if tokens[1].is_empty() {
        "A".to_string()
    } else {
        tokens[1].clone()
    };
    let number = tokens[2].parse::<i32>().ok()?;
    let transaction_date = format_sie_date(&tokens[3])?;
    let description = tokens
        .get(4)
        .cloned()
        .unwrap_or_default();
    let registration_date = tokens.get(5).and_then(|s| format_sie_date(s));

    // Find opening brace `{` (only consume if next non-empty line is `{`)
    let mut found_brace = false;
    while let Some(&next_raw) = lines.peek() {
        let next = next_raw.trim();
        if next.is_empty() {
            lines.next();
            continue;
        }
        if next == "{" {
            lines.next();
            found_brace = true;
        }
        break;
    }

    let mut transactions = Vec::new();
    if found_brace {
        while let Some(trans_raw) = lines.next() {
            let trans_line = trans_raw.trim();
            if trans_line == "}" {
                break;
            }
            if trans_line.starts_with("#TRANS") {
                if let Some(t) = parse_transaction(trans_line) {
                    transactions.push(t);
                }
            }
        }
    }

    let final_description = if description.trim().is_empty() {
        format!("Verifikat {}{}", series, number)
    } else {
        description
    };

    Some(SieVerifier {
        series,
        number,
        transaction_date,
        description: final_description,
        registration_date,
        transactions,
    })
}

fn parse_transaction(line: &str) -> Option<SieTransaction> {
    // SIE4 syntax: #TRANS kontonr {objektlista} belopp [transdat] [transtext] [kvantitet] [sign]
    let tokens = tokenize_sie_line(line);
    if tokens.len() < 3 {
        return None;
    }

    let account_number = tokens[1].parse::<i32>().ok()?;
    let (amount_idx, next_idx) = if tokens[2].starts_with('{') {
        (3, 4)
    } else {
        (2, 3)
    };

    let amount = tokens.get(amount_idx)?.replace(',', ".");
    let transaction_date = tokens.get(next_idx).and_then(|s| format_sie_date(s));
    let description = tokens
        .get(next_idx + 1)
        .filter(|s| !s.trim().is_empty())
        .cloned();

    Some(SieTransaction {
        account_number,
        amount,
        transaction_date,
        description,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_sie_quoted_and_unquoted() {
        let content = b"#FLAGGA 0\r\n#PROGRAM \"Dooer Ledger\" 14.8.1\r\n#FORMAT PC8\r\n#GEN 20260202\r\n#SIETYP 4\r\n#FNAMN \"Test Firma\"\r\n#ORGNR 800101-1234\r\n#RAR 0 20240101 20241231\r\n#KPTYP BAS2024\r\n#VALUTA SEK\r\n#KONTO 1930 F\x94retagskonto\r\n#KONTO 3001 \"F\x94rs\x84ljning 25%\"\r\n#IB 0 1930 15000.50\r\n#VER A 1 20240104 Konsultarvode 20240104\r\n{\r\n#TRANS 1930 {} 1250.00 20240104\r\n#TRANS 3001 {} -1000.00 20240104 \"Faktura 1\"\r\n#TRANS 2611 {} -250.00 20240104\r\n}\r\n";

        let sie = parse_sie4(content).unwrap();
        assert_eq!(sie.company_name.as_deref(), Some("Test Firma"));
        assert_eq!(sie.accounts.len(), 2);
        assert_eq!(sie.accounts[0].name, "Företagskonto");
        assert_eq!(sie.accounts[1].name, "Försäljning 25%");
        assert_eq!(sie.opening_balances.len(), 1);
        assert_eq!(sie.opening_balances[0].amount, "15000.50");
        assert_eq!(sie.verifiers.len(), 1);
        assert_eq!(sie.verifiers[0].description, "Konsultarvode");
        assert_eq!(sie.verifiers[0].transactions.len(), 3);
        assert_eq!(
            sie.verifiers[0].transactions[1].description.as_deref(),
            Some("Faktura 1")
        );
    }
}
