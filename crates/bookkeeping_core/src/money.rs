/// Exact integer money helpers in ören (1 SEK = 100 öre)
/// Eliminates floating-point drift in double-entry accounting and reports.

/// Parse a SEK string (e.g. "1234.56", "-1234,56", "100", "100.5", " 42.00 ") into integer ören.
pub fn parse_sek_to_ore(input: &str) -> Result<i64, String> {
    let s = input.trim().replace(' ', "").replace(',', ".");
    if s.is_empty() {
        return Err("Amount cannot be empty".to_string());
    }

    let (negative, rest) = if let Some(stripped) = s.strip_prefix('-') {
        (true, stripped)
    } else if let Some(stripped) = s.strip_prefix('+') {
        (false, stripped)
    } else {
        (false, s.as_str())
    };

    if rest.is_empty() {
        return Err(format!("Invalid amount format: {}", input));
    }

    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() > 2 {
        return Err(format!("Invalid amount format: {}", input));
    }

    let whole_str = if parts[0].is_empty() { "0" } else { parts[0] };
    if !whole_str.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Invalid amount format: {}", input));
    }
    let whole: i64 = whole_str
        .parse()
        .map_err(|_| format!("Amount out of range: {}", input))?;

    let frac: i64 = if parts.len() == 2 {
        let frac_str = parts[1];
        if !frac_str.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("Invalid amount format: {}", input));
        }
        match frac_str.len() {
            0 => 0,
            1 => frac_str.parse::<i64>().unwrap() * 10,
            2 => frac_str.parse::<i64>().unwrap(),
            _ => {
                // Round half-up to nearest öre if more than 2 decimals appear in imported files
                let first_two: i64 = frac_str[0..2].parse().unwrap();
                let third: u32 = frac_str.chars().nth(2).unwrap().to_digit(10).unwrap();
                if third >= 5 {
                    first_two + 1
                } else {
                    first_two
                }
            }
        }
    } else {
        0
    };

    let total = whole
        .checked_mul(100)
        .and_then(|w| w.checked_add(frac))
        .ok_or_else(|| format!("Amount overflow: {}", input))?;

    Ok(if negative { -total } else { total })
}

/// Format integer ören into a normalized SEK string with 2 decimal places (e.g. "-1234.50").
pub fn format_ore_to_sek(ore: i64) -> String {
    let negative = ore < 0;
    let abs = ore.unsigned_abs();
    let whole = abs / 100;
    let frac = abs % 100;
    if negative {
        format!("-{}.{:02}", whole, frac)
    } else {
        format!("{}.{:02}", whole, frac)
    }
}

/// Convert integer ören to f64 SEK for JSON display fields.
pub fn ore_to_f64(ore: i64) -> f64 {
    (ore as f64) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_and_format_money() {
        assert_eq!(parse_sek_to_ore("1234.56").unwrap(), 123456);
        assert_eq!(parse_sek_to_ore("-1234,56").unwrap(), -123456);
        assert_eq!(parse_sek_to_ore("100").unwrap(), 10000);
        assert_eq!(parse_sek_to_ore("100.5").unwrap(), 10050);
        assert_eq!(parse_sek_to_ore("-0.05").unwrap(), -5);
        assert_eq!(parse_sek_to_ore("0.00").unwrap(), 0);
        assert_eq!(format_ore_to_sek(123456), "1234.56");
        assert_eq!(format_ore_to_sek(-5), "-0.05");
        assert_eq!(format_ore_to_sek(0), "0.00");
        assert!(parse_sek_to_ore("abc").is_err());
        assert!(parse_sek_to_ore("").is_err());
    }
}
