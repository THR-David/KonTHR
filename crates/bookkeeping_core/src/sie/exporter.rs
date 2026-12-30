use crate::db::{
    AccountRepository, FiscalYearRepository, OpeningBalanceRepository, SettingsRepository,
};
use crate::models::{Transaction, Verifier};
use crate::money::{format_ore_to_sek, parse_sek_to_ore};
use crate::sie::encoding::encode_cp437;
use crate::{CoreError, CoreResult};
use chrono::Utc;
use sqlx::SqlitePool;
use std::collections::{BTreeMap, HashMap};

fn quote_sie(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", escaped)
}

fn sie_date(iso: &str) -> String {
    iso.replace('-', "")
}

/// Export a fiscal year's bookkeeping as an official Swedish SIE4 (#SIETYP 4, #FORMAT PC8) byte buffer.
pub async fn export_sie4_from_db(
    pool: &SqlitePool,
    fiscal_year_id: Option<i64>,
) -> CoreResult<(String, Vec<u8>)> {
    let fy_repo = FiscalYearRepository::new(pool);
    let fy = match fiscal_year_id {
        Some(id) => fy_repo.get_by_id(id).await?,
        None => fy_repo.get_active().await?.ok_or_else(|| {
            CoreError::Validation("Inget aktivt räkenskapsår att exportera".to_string())
        })?,
    };

    let settings = SettingsRepository::new(pool).get().await?;
    let accounts = AccountRepository::new(pool).list(None, false).await?;
    let obs = OpeningBalanceRepository::new(pool)
        .list_by_fiscal_year(fy.id)
        .await?;

    let verifiers = sqlx::query_as::<_, Verifier>(
        "SELECT * FROM verifiers WHERE fiscal_year_id = ? ORDER BY series ASC, number ASC",
    )
    .bind(fy.id)
    .fetch_all(pool)
    .await?;

    let acc_num_by_id: HashMap<i64, i32> = accounts
        .iter()
        .map(|a| (a.id, a.account_number))
        .collect();

    let mut out = String::new();
    let today = Utc::now().format("%Y%m%d").to_string();

    // Header
    out.push_str("#FLAGGA 0\r\n");
    out.push_str("#PROGRAM \"KonTHR\" 0.10.0\r\n");
    out.push_str("#FORMAT PC8\r\n");
    out.push_str(&format!("#GEN {}\r\n", today));
    out.push_str("#SIETYP 4\r\n");
    out.push_str("#FTYP EF\r\n");
    if !settings.org_number.trim().is_empty() {
        out.push_str(&format!("#ORGNR {}\r\n", settings.org_number.trim()));
    }
    if !settings.address.trim().is_empty() || !settings.city.trim().is_empty() {
        let postal_city = format!("{} {}", settings.postal_code.trim(), settings.city.trim())
            .trim()
            .to_string();
        out.push_str(&format!(
            "#ADRESS \"\" {} {} \"\"\r\n",
            quote_sie(settings.address.trim()),
            quote_sie(&postal_city)
        ));
    }
    out.push_str(&format!("#FNAMN {}\r\n", quote_sie(&settings.company_name)));
    out.push_str(&format!(
        "#RAR 0 {} {}\r\n",
        sie_date(&fy.start_date),
        sie_date(&fy.end_date)
    ));
    out.push_str("#KPTYP BAS2024\r\n");
    out.push_str("#VALUTA SEK\r\n");

    // Accounts (#KONTO)
    for acc in &accounts {
        out.push_str(&format!(
            "#KONTO {} {}\r\n",
            acc.account_number,
            quote_sie(&acc.name)
        ));
    }

    // Track #IB, #UB (1000-2999), and #RES (3000-8999) in exact ören
    let mut ib_by_num: BTreeMap<i32, i64> = BTreeMap::new();
    let mut movement_by_num: BTreeMap<i32, i64> = BTreeMap::new();

    for ob in &obs {
        let ore = parse_sek_to_ore(&ob.amount).unwrap_or(0);
        if ore != 0 {
            *ib_by_num.entry(ob.account_number).or_insert(0) += ore;
        }
    }

    // Preload all transactions for these verifiers
    let mut ver_blocks = String::new();
    for v in &verifiers {
        let txs = sqlx::query_as::<_, Transaction>(
            "SELECT * FROM transactions WHERE verifier_id = ? ORDER BY id ASC",
        )
        .bind(v.id)
        .fetch_all(pool)
        .await?;

        let vdate = v.transaction_date.format("%Y%m%d").to_string();
        let rdate = v.registration_date.format("%Y%m%d").to_string();
        ver_blocks.push_str(&format!(
            "#VER {} {} {} {} {}\r\n{{\r\n",
            v.series,
            v.number,
            vdate,
            quote_sie(&v.description),
            rdate
        ));

        for t in &txs {
            let Some(&acc_num) = acc_num_by_id.get(&t.account_id) else {
                continue;
            };
            let ore = t.amount_ore();
            *movement_by_num.entry(acc_num).or_insert(0) += ore;

            let desc_part = match &t.description {
                Some(d) if !d.trim().is_empty() => format!(" {}", quote_sie(d.trim())),
                _ => String::new(),
            };
            ver_blocks.push_str(&format!(
                "   #TRANS {} {{}} {} {}{}\r\n",
                acc_num,
                format_ore_to_sek(ore),
                vdate,
                desc_part
            ));
        }

        ver_blocks.push_str("}\r\n");
    }

    // Write #IB 0
    for (&acc_num, &ore) in &ib_by_num {
        if ore != 0 {
            out.push_str(&format!("#IB 0 {} {}\r\n", acc_num, format_ore_to_sek(ore)));
        }
    }

    // Write #UB 0 (for balance sheet accounts 1000..=2999)
    let mut all_nums: BTreeMap<i32, ()> = BTreeMap::new();
    for &n in ib_by_num.keys() {
        all_nums.insert(n, ());
    }
    for &n in movement_by_num.keys() {
        all_nums.insert(n, ());
    }

    for &acc_num in all_nums.keys() {
        let ib = ib_by_num.get(&acc_num).copied().unwrap_or(0);
        let mov = movement_by_num.get(&acc_num).copied().unwrap_or(0);
        if (1000..=2999).contains(&acc_num) {
            let ub = ib + mov;
            if ub != 0 {
                out.push_str(&format!("#UB 0 {} {}\r\n", acc_num, format_ore_to_sek(ub)));
            }
        } else if (3000..=8999).contains(&acc_num) && mov != 0 {
            out.push_str(&format!(
                "#RES 0 {} {}\r\n",
                acc_num,
                format_ore_to_sek(mov)
            ));
        }
    }

    // Write all #VER blocks
    out.push_str(&ver_blocks);

    let filename = format!("konthr_{}_{}.se", fy.start_date, fy.end_date);
    let bytes = encode_cp437(&out);
    Ok((filename, bytes))
}
