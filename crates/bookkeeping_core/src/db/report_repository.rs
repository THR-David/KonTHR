use crate::db::{AccountRepository, SettingsRepository, VerifierRepository};
use crate::models::{CreateVerifierWithTransactions, NewVerifierLine, Verifier};
use crate::money::{format_ore_to_sek, ore_to_f64, parse_sek_to_ore};
use crate::{CoreError, CoreResult};
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBalance {
    pub account_id: i64,
    pub account_number: i32,
    pub account_name: String,
    pub balance: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSheet {
    pub assets: Vec<AccountBalance>,
    pub equity: Vec<AccountBalance>,
    pub liabilities: Vec<AccountBalance>,
    pub total_assets: f64,
    pub total_equity: f64,
    pub calculated_result: f64,
    pub total_liabilities: f64,
    pub total_equity_and_liabilities: f64,
    pub is_balanced: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeStatementGroup {
    pub code: String,
    pub title: String,
    pub accounts: Vec<AccountBalance>,
    pub subtotal: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeStatement {
    pub groups: Vec<IncomeStatementGroup>,
    pub revenues: Vec<AccountBalance>,
    pub expenses: Vec<AccountBalance>,
    pub total_revenue: f64,
    pub total_expenses: f64,
    pub net_income: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyPoint {
    pub month: String, // YYYY-MM
    pub revenue: f64,
    pub expenses: f64,
    pub net_income: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VatReport {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub sales_25: f64,
    pub sales_12: f64,
    pub sales_6: f64,
    pub sales_exempt: f64,
    pub total_sales_base: f64,
    pub outgoing_vat_25: f64,
    pub outgoing_vat_12: f64,
    pub outgoing_vat_6: f64,
    pub eu_goods_purchases: f64,
    pub eu_services_purchases: f64,
    pub eu_reverse_charge_vat_25: f64,
    pub total_outgoing_vat: f64,
    pub incoming_vat: f64,
    pub net_vat: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralLedgerEntry {
    pub verifier_id: i64,
    pub verifier_ref: String,
    pub transaction_date: String,
    pub description: String,
    pub debit: f64,
    pub credit: f64,
    pub running_balance: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralLedger {
    pub account_id: i64,
    pub account_number: i32,
    pub account_name: String,
    pub opening_balance: f64,
    pub entries: Vec<GeneralLedgerEntry>,
    pub total_debit: f64,
    pub total_credit: f64,
    pub closing_balance: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialBalanceRow {
    pub account_id: i64,
    pub account_number: i32,
    pub account_name: String,
    pub opening_balance: f64,
    pub period_debit: f64,
    pub period_credit: f64,
    pub period_change: f64,
    pub closing_balance: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialBalance {
    pub rows: Vec<TrialBalanceRow>,
    pub total_opening_balance: f64,
    pub total_debit: f64,
    pub total_credit: f64,
    pub total_closing_balance: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NeBilagaLine {
    pub box_code: String,
    pub sru_code: String,
    pub label: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NeBilagaReport {
    pub balance_lines: Vec<NeBilagaLine>,
    pub income_lines: Vec<NeBilagaLine>,
    pub total_assets: f64,
    pub total_equity_and_liabilities: f64,
    pub accounting_result: f64,
}

pub struct ReportRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> ReportRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    /// Helper: load opening balances in ören keyed by account_id -> (account_number, account_name, ore)
    async fn load_opening_balances_ore(
        &self,
        fiscal_year_id: Option<i64>,
    ) -> CoreResult<HashMap<i64, (i32, String, i64)>> {
        let mut map = HashMap::new();
        let Some(fy_id) = fiscal_year_id else {
            return Ok(map);
        };

        let rows: Vec<(i64, i32, String, String)> = sqlx::query_as(
            r#"
            SELECT a.id, a.account_number, a.name, ob.amount
            FROM opening_balances ob
            JOIN accounts a ON a.id = ob.account_id
            WHERE ob.fiscal_year_id = ?
            "#,
        )
        .bind(fy_id)
        .fetch_all(self.pool)
        .await?;

        for (acc_id, acc_num, name, amt) in rows {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            map.entry(acc_id)
                .and_modify(|(_, _, total)| *total += ore)
                .or_insert((acc_num, name, ore));
        }
        Ok(map)
    }

    /// Helper: load transactions matching fiscal year and optional date bounds
    async fn load_transactions_filtered(
        &self,
        fiscal_year_id: Option<i64>,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<Vec<(i64, i32, String, String, String)>> {
        // Returns (account_id, account_number, account_name, transaction_date, amount_str)
        let rows: Vec<(i64, i32, String, String, String)> = if let Some(fy_id) = fiscal_year_id {
            sqlx::query_as(
                r#"
                SELECT a.id, a.account_number, a.name, v.transaction_date, t.amount
                FROM transactions t
                JOIN verifiers v ON v.id = t.verifier_id
                JOIN accounts a ON a.id = t.account_id
                WHERE v.fiscal_year_id = ?
                "#,
            )
            .bind(fy_id)
            .fetch_all(self.pool)
            .await?
        } else {
            sqlx::query_as(
                r#"
                SELECT a.id, a.account_number, a.name, v.transaction_date, t.amount
                FROM transactions t
                JOIN verifiers v ON v.id = t.verifier_id
                JOIN accounts a ON a.id = t.account_id
                "#,
            )
            .fetch_all(self.pool)
            .await?
        };

        Ok(rows
            .into_iter()
            .filter(|(_, _, _, date, _)| {
                let after_from = from_date.map(|f| date.as_str() >= f).unwrap_or(true);
                let before_to = to_date.map(|t| date.as_str() <= t).unwrap_or(true);
                after_from && before_to
            })
            .collect())
    }

    /// Current closing balance per account_id for the fiscal year (used by Kontoplan & Dashboard)
    pub async fn account_balances(&self, fiscal_year_id: Option<i64>) -> CoreResult<HashMap<i64, f64>> {
        let mut totals: HashMap<i64, i64> = HashMap::new();
        for (acc_id, (_, _, ore)) in self.load_opening_balances_ore(fiscal_year_id).await? {
            *totals.entry(acc_id).or_insert(0) += ore;
        }
        for (acc_id, _, _, _, amt) in self.load_transactions_filtered(fiscal_year_id, None, None).await? {
            *totals.entry(acc_id).or_insert(0) += parse_sek_to_ore(&amt).unwrap_or(0);
        }
        Ok(totals.into_iter().map(|(k, v)| (k, ore_to_f64(v))).collect())
    }

    /// Generate Balance Sheet (Balansräkning) including opening balances (#IB) and calculated result
    pub async fn balance_sheet(
        &self,
        fiscal_year_id: Option<i64>,
        to_date: Option<&str>,
    ) -> CoreResult<BalanceSheet> {
        let mut combined: HashMap<i64, (i32, String, i64)> =
            self.load_opening_balances_ore(fiscal_year_id).await?;

        let txs = self
            .load_transactions_filtered(fiscal_year_id, None, to_date)
            .await?;
        for (acc_id, acc_num, name, _, amt) in txs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            combined
                .entry(acc_id)
                .and_modify(|(_, _, total)| *total += ore)
                .or_insert((acc_num, name, ore));
        }

        let mut assets = Vec::new();
        let mut equity = Vec::new();
        let mut liabilities = Vec::new();

        let mut total_assets_ore: i64 = 0;
        let mut total_equity_ore: i64 = 0;
        let mut total_liabilities_ore: i64 = 0;
        let mut pl_net_ore: i64 = 0; // sum of 3000..=8999; negative means profit (credit > debit)

        for (account_id, (account_number, account_name, ore)) in combined {
            match account_number {
                1000..=1999 => {
                    if ore != 0 {
                        total_assets_ore += ore;
                        assets.push(AccountBalance {
                            account_id,
                            account_number,
                            account_name,
                            balance: ore_to_f64(ore),
                        });
                    }
                }
                2000..=2099 => {
                    if ore != 0 {
                        // Equity is normally credit (negative in raw ledger); display positive for credit equity
                        let display_ore = -ore;
                        total_equity_ore += display_ore;
                        equity.push(AccountBalance {
                            account_id,
                            account_number,
                            account_name,
                            balance: ore_to_f64(display_ore),
                        });
                    }
                }
                2100..=2999 => {
                    if ore != 0 {
                        // Liabilities are normally credit (negative in raw ledger); display positive for credit liability
                        let display_ore = -ore;
                        total_liabilities_ore += display_ore;
                        liabilities.push(AccountBalance {
                            account_id,
                            account_number,
                            account_name,
                            balance: ore_to_f64(display_ore),
                        });
                    }
                }
                3000..=8999 => {
                    pl_net_ore += ore;
                }
                _ => {}
            }
        }

        assets.sort_by_key(|a| a.account_number);
        equity.sort_by_key(|a| a.account_number);
        liabilities.sort_by_key(|a| a.account_number);

        // Profit is -pl_net_ore (since revenues are credit/negative and expenses are debit/positive)
        let calculated_result_ore = -pl_net_ore;
        let total_eq_liab_ore = total_equity_ore + calculated_result_ore + total_liabilities_ore;
        let is_balanced = total_assets_ore == total_eq_liab_ore;

        Ok(BalanceSheet {
            assets,
            equity,
            liabilities,
            total_assets: ore_to_f64(total_assets_ore),
            total_equity: ore_to_f64(total_equity_ore),
            calculated_result: ore_to_f64(calculated_result_ore),
            total_liabilities: ore_to_f64(total_liabilities_ore),
            total_equity_and_liabilities: ore_to_f64(total_eq_liab_ore),
            is_balanced,
        })
    }

    /// Generate Income Statement (Resultaträkning) with Swedish BAS groups
    pub async fn income_statement(
        &self,
        fiscal_year_id: Option<i64>,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<IncomeStatement> {
        let txs = self
            .load_transactions_filtered(fiscal_year_id, from_date, to_date)
            .await?;

        let mut combined: HashMap<i64, (i32, String, i64)> = HashMap::new();
        for (acc_id, acc_num, name, _, amt) in txs {
            if !(3000..=8998).contains(&acc_num) {
                continue;
            }
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            combined
                .entry(acc_id)
                .and_modify(|(_, _, total)| *total += ore)
                .or_insert((acc_num, name, ore));
        }

        let mut net_sales = Vec::new();
        let mut other_rev = Vec::new();
        let mut goods = Vec::new();
        let mut external_exp = Vec::new();
        let mut personnel = Vec::new();
        let mut depreciation = Vec::new();
        let mut financial = Vec::new();

        let mut revenues = Vec::new();
        let mut expenses = Vec::new();

        let mut total_revenue_ore: i64 = 0;
        let mut total_expenses_ore: i64 = 0;

        for (account_id, (account_number, account_name, ore)) in combined {
            if ore == 0 {
                continue;
            }
            // In double-entry: revenue accounts (3xxx, 83xx) are credit (negative),
            // expense accounts (4xxx-7xxx, 84xx-89xx) are debit (positive).
            match account_number {
                3000..=3799 => {
                    let amt = -ore;
                    total_revenue_ore += amt;
                    let item = AccountBalance {
                        account_id,
                        account_number,
                        account_name,
                        balance: ore_to_f64(amt),
                    };
                    net_sales.push(item.clone());
                    revenues.push(item);
                }
                3800..=3999 => {
                    let amt = -ore;
                    total_revenue_ore += amt;
                    let item = AccountBalance {
                        account_id,
                        account_number,
                        account_name,
                        balance: ore_to_f64(amt),
                    };
                    other_rev.push(item.clone());
                    revenues.push(item);
                }
                4000..=4999 => {
                    total_expenses_ore += ore;
                    let item = AccountBalance {
                        account_id,
                        account_number,
                        account_name,
                        balance: ore_to_f64(ore),
                    };
                    goods.push(item.clone());
                    expenses.push(item);
                }
                5000..=6999 => {
                    total_expenses_ore += ore;
                    let item = AccountBalance {
                        account_id,
                        account_number,
                        account_name,
                        balance: ore_to_f64(ore),
                    };
                    external_exp.push(item.clone());
                    expenses.push(item);
                }
                7000..=7699 => {
                    total_expenses_ore += ore;
                    let item = AccountBalance {
                        account_id,
                        account_number,
                        account_name,
                        balance: ore_to_f64(ore),
                    };
                    personnel.push(item.clone());
                    expenses.push(item);
                }
                7700..=7999 => {
                    total_expenses_ore += ore;
                    let item = AccountBalance {
                        account_id,
                        account_number,
                        account_name,
                        balance: ore_to_f64(ore),
                    };
                    depreciation.push(item.clone());
                    expenses.push(item);
                }
                8000..=8999 => {
                    // 83xx financial income (credit negative -> positive income), 84xx+ financial expenses (debit positive)
                    if (8300..=8399).contains(&account_number) {
                        let amt = -ore;
                        total_revenue_ore += amt;
                        let item = AccountBalance {
                            account_id,
                            account_number,
                            account_name,
                            balance: ore_to_f64(amt),
                        };
                        financial.push(item.clone());
                        revenues.push(item);
                    } else {
                        total_expenses_ore += ore;
                        let item = AccountBalance {
                            account_id,
                            account_number,
                            account_name,
                            balance: ore_to_f64(-ore), // negative impact on net result inside financial group
                        };
                        financial.push(item);
                        expenses.push(AccountBalance {
                            account_id,
                            account_number,
                            account_name: String::new(), // replaced below
                            balance: ore_to_f64(ore),
                        });
                    }
                }
                _ => {}
            }
        }

        // Fix name on expenses pushed from 8xxx
        for e in &mut expenses {
            if e.account_name.is_empty() {
                if let Some(f) = financial.iter().find(|f| f.account_id == e.account_id) {
                    e.account_name = f.account_name.clone();
                }
            }
        }

        for list in [
            &mut net_sales,
            &mut other_rev,
            &mut goods,
            &mut external_exp,
            &mut personnel,
            &mut depreciation,
            &mut financial,
            &mut revenues,
            &mut expenses,
        ] {
            list.sort_by_key(|a| a.account_number);
        }

        let make_group = |code: &str, title: &str, accounts: Vec<AccountBalance>| {
            let subtotal: f64 = accounts.iter().map(|a| a.balance).sum();
            IncomeStatementGroup {
                code: code.to_string(),
                title: title.to_string(),
                accounts,
                subtotal: (subtotal * 100.0).round() / 100.0,
            }
        };

        let groups = vec![
            make_group("30-37", "Nettoomsättning", net_sales),
            make_group("38-39", "Övriga rörelseintäkter", other_rev),
            make_group("40-49", "Råvaror och handelsvaror", goods),
            make_group("50-69", "Övriga externa kostnader", external_exp),
            make_group("70-76", "Personalkostnader", personnel),
            make_group("77-79", "Avskrivningar och övriga rörelsekostnader", depreciation),
            make_group("80-89", "Finansiella poster", financial),
        ];

        let net_income_ore = total_revenue_ore - total_expenses_ore;

        Ok(IncomeStatement {
            groups,
            revenues,
            expenses,
            total_revenue: ore_to_f64(total_revenue_ore),
            total_expenses: ore_to_f64(total_expenses_ore),
            net_income: ore_to_f64(net_income_ore),
        })
    }

    /// Monthly revenue vs expenses breakdown for Dashboard chart
    pub async fn monthly_overview(&self, fiscal_year_id: Option<i64>) -> CoreResult<Vec<MonthlyPoint>> {
        let txs = self
            .load_transactions_filtered(fiscal_year_id, None, None)
            .await?;

        let mut months: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        for (_, acc_num, _, date, amt) in txs {
            if date.len() < 7 {
                continue;
            }
            let ym = date[0..7].to_string();
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            let entry = months.entry(ym).or_insert((0, 0));
            match acc_num {
                3000..=3999 | 8300..=8399 => entry.0 += -ore,
                4000..=8299 | 8400..=8998 => entry.1 += ore,
                _ => {}
            }
        }

        Ok(months
            .into_iter()
            .map(|(month, (rev, exp))| MonthlyPoint {
                month,
                revenue: ore_to_f64(rev),
                expenses: ore_to_f64(exp),
                net_income: ore_to_f64(rev - exp),
            })
            .collect())
    }

    /// General Ledger (Huvudbok) for a single account
    pub async fn general_ledger(
        &self,
        account_id: i64,
        fiscal_year_id: Option<i64>,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<GeneralLedger> {
        let (acc_num, acc_name): (i32, String) =
            sqlx::query_as("SELECT account_number, name FROM accounts WHERE id = ?")
                .bind(account_id)
                .fetch_one(self.pool)
                .await?;

        let mut opening_ore: i64 = 0;
        if let Some(fy_id) = fiscal_year_id {
            let ob: Option<(String,)> = sqlx::query_as(
                "SELECT amount FROM opening_balances WHERE fiscal_year_id = ? AND account_id = ?",
            )
            .bind(fy_id)
            .bind(account_id)
            .fetch_optional(self.pool)
            .await?;
            if let Some((amt,)) = ob {
                opening_ore = parse_sek_to_ore(&amt).unwrap_or(0);
            }
        }

        let rows: Vec<(i64, String, i32, String, String, Option<String>, String)> =
            if let Some(fy_id) = fiscal_year_id {
                sqlx::query_as(
                    r#"
                    SELECT v.id, v.series, v.number, v.transaction_date, v.description, t.description, t.amount
                    FROM transactions t
                    JOIN verifiers v ON v.id = t.verifier_id
                    WHERE t.account_id = ? AND v.fiscal_year_id = ?
                    ORDER BY v.transaction_date ASC, v.series ASC, v.number ASC, t.id ASC
                    "#,
                )
                .bind(account_id)
                .bind(fy_id)
                .fetch_all(self.pool)
                .await?
            } else {
                sqlx::query_as(
                    r#"
                    SELECT v.id, v.series, v.number, v.transaction_date, v.description, t.description, t.amount
                    FROM transactions t
                    JOIN verifiers v ON v.id = t.verifier_id
                    WHERE t.account_id = ?
                    ORDER BY v.transaction_date ASC, v.series ASC, v.number ASC, t.id ASC
                    "#,
                )
                .bind(account_id)
                .fetch_all(self.pool)
                .await?
            };

        let mut running_ore = opening_ore;
        let mut entries = Vec::new();
        let mut total_debit_ore: i64 = 0;
        let mut total_credit_ore: i64 = 0;

        for (vid, series, number, date, v_desc, t_desc, amt) in rows {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);

            // Transactions before `from_date` roll into the effective opening balance
            if let Some(from) = from_date {
                if date.as_str() < from {
                    opening_ore += ore;
                    running_ore += ore;
                    continue;
                }
            }
            if let Some(to) = to_date {
                if date.as_str() > to {
                    continue;
                }
            }

            running_ore += ore;
            let (debit_ore, credit_ore) = if ore >= 0 {
                total_debit_ore += ore;
                (ore, 0)
            } else {
                total_credit_ore += -ore;
                (0, -ore)
            };

            let desc = match t_desc {
                Some(ref td) if !td.trim().is_empty() && td.trim() != v_desc.trim() => {
                    format!("{} — {}", v_desc, td)
                }
                _ => v_desc,
            };

            entries.push(GeneralLedgerEntry {
                verifier_id: vid,
                verifier_ref: format!("{}{}", series, number),
                transaction_date: date,
                description: desc,
                debit: ore_to_f64(debit_ore),
                credit: ore_to_f64(credit_ore),
                running_balance: ore_to_f64(running_ore),
            });
        }

        Ok(GeneralLedger {
            account_id,
            account_number: acc_num,
            account_name: acc_name,
            opening_balance: ore_to_f64(opening_ore),
            entries,
            total_debit: ore_to_f64(total_debit_ore),
            total_credit: ore_to_f64(total_credit_ore),
            closing_balance: ore_to_f64(running_ore),
        })
    }

    /// Trial Balance (Råbalans / Saldobalans)
    pub async fn trial_balance(
        &self,
        fiscal_year_id: Option<i64>,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<TrialBalance> {
        let obs = self.load_opening_balances_ore(fiscal_year_id).await?;
        let txs = self
            .load_transactions_filtered(fiscal_year_id, from_date, to_date)
            .await?;

        // account_id -> (acc_num, acc_name, ib_ore, debit_ore, credit_ore)
        let mut map: HashMap<i64, (i32, String, i64, i64, i64)> = HashMap::new();
        for (acc_id, (num, name, ib)) in obs {
            map.insert(acc_id, (num, name, ib, 0, 0));
        }

        for (acc_id, num, name, _, amt) in txs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            let entry = map.entry(acc_id).or_insert((num, name, 0, 0, 0));
            if ore >= 0 {
                entry.3 += ore;
            } else {
                entry.4 += -ore;
            }
        }

        let mut rows: Vec<TrialBalanceRow> = Vec::new();
        let mut total_ib: i64 = 0;
        let mut total_deb: i64 = 0;
        let mut total_cred: i64 = 0;
        let mut total_ub: i64 = 0;

        for (account_id, (account_number, account_name, ib, deb, cred)) in map {
            let change = deb - cred;
            let ub = ib + change;
            if ib == 0 && deb == 0 && cred == 0 {
                continue;
            }
            total_ib += ib;
            total_deb += deb;
            total_cred += cred;
            total_ub += ub;

            rows.push(TrialBalanceRow {
                account_id,
                account_number,
                account_name,
                opening_balance: ore_to_f64(ib),
                period_debit: ore_to_f64(deb),
                period_credit: ore_to_f64(cred),
                period_change: ore_to_f64(change),
                closing_balance: ore_to_f64(ub),
            });
        }

        rows.sort_by_key(|r| r.account_number);

        Ok(TrialBalance {
            rows,
            total_opening_balance: ore_to_f64(total_ib),
            total_debit: ore_to_f64(total_deb),
            total_credit: ore_to_f64(total_cred),
            total_closing_balance: ore_to_f64(total_ub),
        })
    }

    /// Swedish VAT Declaration (Momsdeklaration) with accurate BAS account ranges
    /// - 2610..=2613, 2616..=2619: Utgående moms 25% (Ruta 10, credit = negative -> negate)
    /// - 2614..=2615: Utgående moms omvänd skattskyldighet EU 25% (Ruta 30)
    /// - 2620..=2629: Utgående moms 12% (Ruta 11)
    /// - 2630..=2639: Utgående moms 6% (Ruta 12)
    /// - 2640..=2649: Ingående moms (Ruta 48, incl. 2645 EU reverse-charge incoming VAT)
    /// - 4515..=4519: Inköp av varor från annat EU-land (Ruta 20)
    /// - 4531..=4538: Inköp av tjänster från annat EU-land enligt huvudregeln (Ruta 21)
    pub async fn vat_report(
        &self,
        fiscal_year_id: Option<i64>,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<VatReport> {
        let txs = self
            .load_transactions_filtered(fiscal_year_id, from_date, to_date)
            .await?;

        let mut out_25: i64 = 0;
        let mut out_12: i64 = 0;
        let mut out_6: i64 = 0;
        let mut eu_vat_25: i64 = 0;
        let mut in_vat: i64 = 0;

        let mut sales_25: i64 = 0;
        let mut sales_12: i64 = 0;
        let mut sales_6: i64 = 0;
        let mut sales_exempt: i64 = 0;
        let mut eu_goods: i64 = 0;
        let mut eu_services: i64 = 0;

        for (_, acc_num, _, _, amt) in txs {
            let ore = parse_sek_to_ore(&amt).unwrap_or(0);
            match acc_num {
                2614 | 2615 => eu_vat_25 += -ore,
                2610..=2619 => out_25 += -ore,
                2620..=2629 => out_12 += -ore,
                2630..=2639 => out_6 += -ore,
                2640..=2649 => in_vat += ore,
                3000 | 3001 | 3010 | 3011 | 3041 => sales_25 += -ore,
                3002 | 3012 | 3042 => sales_12 += -ore,
                3003 | 3013 | 3043 => sales_6 += -ore,
                3004 | 3014 | 3044 => sales_exempt += -ore,
                4515..=4519 => eu_goods += ore,
                4531..=4538 => eu_services += ore,
                _ => {}
            }
        }

        let total_sales_base = sales_25 + sales_12 + sales_6;
        let total_outgoing = out_25 + out_12 + out_6 + eu_vat_25;
        let net_vat = total_outgoing - in_vat;

        Ok(VatReport {
            from_date: from_date.map(|s| s.to_string()),
            to_date: to_date.map(|s| s.to_string()),
            sales_25: ore_to_f64(sales_25),
            sales_12: ore_to_f64(sales_12),
            sales_6: ore_to_f64(sales_6),
            sales_exempt: ore_to_f64(sales_exempt),
            total_sales_base: ore_to_f64(total_sales_base),
            outgoing_vat_25: ore_to_f64(out_25),
            outgoing_vat_12: ore_to_f64(out_12),
            outgoing_vat_6: ore_to_f64(out_6),
            eu_goods_purchases: ore_to_f64(eu_goods),
            eu_services_purchases: ore_to_f64(eu_services),
            eu_reverse_charge_vat_25: ore_to_f64(eu_vat_25),
            total_outgoing_vat: ore_to_f64(total_outgoing),
            incoming_vat: ore_to_f64(in_vat),
            net_vat: ore_to_f64(net_vat),
        })
    }

    /// Swedish NE-bilaga / K1 Förenklat Årsbokslut summary (SKV 2161) for Enskild Firma
    pub async fn ne_bilaga_summary(&self, fiscal_year_id: Option<i64>) -> CoreResult<NeBilagaReport> {
        let mut combined: HashMap<i32, i64> = HashMap::new();
        for (_, (num, _, ore)) in self.load_opening_balances_ore(fiscal_year_id).await? {
            *combined.entry(num).or_insert(0) += ore;
        }
        for (_, num, _, _, amt) in self
            .load_transactions_filtered(fiscal_year_id, None, None)
            .await?
        {
            *combined.entry(num).or_insert(0) += parse_sek_to_ore(&amt).unwrap_or(0);
        }

        let sum_range = |from: i32, to: i32, negate: bool| -> i64 {
            let s: i64 = combined
                .iter()
                .filter(|(&n, _)| n >= from && n <= to)
                .map(|(_, &v)| v)
                .sum();
            if negate { -s } else { s }
        };

        // Balance sheet boxes (SKV 2161 NE-bilaga B1–B16)
        let b1 = sum_range(1000, 1099, false); // Immateriella anläggningstillgångar
        let b2 = sum_range(1100, 1129, false) + sum_range(1140, 1199, false); // Byggnader och markanläggningar
        let b3 = sum_range(1130, 1139, false); // Mark och andra tillgångar som inte får skrivas av
        let b4 = sum_range(1200, 1299, false); // Maskiner och inventarier
        let b5 = sum_range(1300, 1399, false); // Övriga anläggningstillgångar
        let b6 = sum_range(1400, 1499, false); // Varulager
        let b7 = sum_range(1500, 1599, false); // Kundfordringar
        let b8 = sum_range(1600, 1799, false); // Övriga fordringar
        let b9 = sum_range(1900, 1999, false); // Kassa och bank
        let total_assets = b1 + b2 + b3 + b4 + b5 + b6 + b7 + b8 + b9;

        // Income statement boxes (SKV 2161 NE-bilaga R1–R11)
        let r1 = sum_range(3000, 3799, true); // Försäljning och utfört arbete samt övriga momspliktiga intäkter
        let r2 = sum_range(3800, 3999, true); // Momsfria intäkter / övriga rörelseintäkter
        let r4 = sum_range(8300, 8399, true); // Ränteintäkter m.m.
        let r5 = sum_range(4000, 4999, false); // Varor, material och tjänster
        let r6 = sum_range(5000, 6999, false); // Övriga externa kostnader
        let r7 = sum_range(7000, 7699, false); // Anställd personal
        let r8 = sum_range(8400, 8499, false); // Räntekostnader m.m.
        let r9 = sum_range(7710, 7729, false) + sum_range(7820, 7829, false); // Avskrivningar byggnader
        let r10 = sum_range(7730, 7799, false)
            + sum_range(7810, 7819, false)
            + sum_range(7830, 7899, false); // Avskrivningar maskiner, inventarier och immateriella

        let accounting_result = r1 + r2 + r4 - r5 - r6 - r7 - r8 - r9 - r10;

        let unclosed_result = -sum_range(3000, 8999, false);
        let b10 = sum_range(2000, 2099, true) + unclosed_result; // Eget kapital (inkl ej bokfört resultat)
        let b11 = sum_range(2100, 2199, true); // Obeskattade reserver
        let b12 = sum_range(2200, 2299, true); // Avsättningar
        let b13 = sum_range(2300, 2399, true); // Låneskulder
        let b14 = sum_range(2500, 2699, true); // Skatteskulder / Momsskuld
        let b15 = sum_range(2440, 2449, true); // Leverantörsskulder
        let b16 = sum_range(2400, 2439, true)
            + sum_range(2450, 2499, true)
            + sum_range(2700, 2999, true); // Övriga skulder
        let total_eq_liab = b10 + b11 + b12 + b13 + b14 + b15 + b16;

        let line = |code: &str, sru: &str, label: &str, ore: i64| NeBilagaLine {
            box_code: code.to_string(),
            sru_code: sru.to_string(),
            label: label.to_string(),
            amount: ore_to_f64(ore),
        };

        Ok(NeBilagaReport {
            balance_lines: vec![
                line("B1", "7200", "Immateriella anläggningstillgångar (10xx)", b1),
                line("B2", "7210", "Byggnader och markanläggningar (1100–1129, 1140–1199)", b2),
                line("B3", "7211", "Mark och andra tillgångar som inte får skrivas av (113x)", b3),
                line("B4", "7212", "Maskiner och inventarier (12xx)", b4),
                line("B5", "7213", "Övriga anläggningstillgångar (13xx)", b5),
                line("B6", "7240", "Varulager (14xx)", b6),
                line("B7", "7250", "Kundfordringar (15xx)", b7),
                line("B8", "7260", "Övriga fordringar (16xx–17xx)", b8),
                line("B9", "7280", "Kassa och bank (19xx)", b9),
                line("B10", "7300", "Eget kapital inkl. årets resultat (20xx)", b10),
                line("B11", "7320", "Obeskattade reserver (21xx)", b11),
                line("B12", "7330", "Avsättningar (22xx)", b12),
                line("B13", "7380", "Låneskulder (23xx)", b13),
                line("B14", "7381", "Skatte- och momsskulder (25xx–26xx)", b14),
                line("B15", "7382", "Leverantörsskulder (244x)", b15),
                line("B16", "7383", "Övriga skulder (24xx, 27xx–29xx)", b16),
            ],
            income_lines: vec![
                line("R1", "7400", "Försäljning och utfört arbete samt övriga momspliktiga intäkter (30–37xx)", r1),
                line("R2", "7401", "Momsfria intäkter / övriga rörelseintäkter (38–39xx)", r2),
                line("R4", "7403", "Ränteintäkter m.m. (83xx)", r4),
                line("R5", "7500", "Varor, material och tjänster (40–49xx)", r5),
                line("R6", "7501", "Övriga externa kostnader (50–69xx)", r6),
                line("R7", "7502", "Anställd personal (70–76xx)", r7),
                line("R8", "7503", "Räntekostnader m.m. (84xx)", r8),
                line("R9", "7504", "Avskrivningar och nedskrivningar byggnader (771–772, 782x)", r9),
                line("R10", "7505", "Avskrivningar maskiner, inventarier och immateriella (773–779, 783–789x)", r10),
                line("R11", "7440", "Bokfört resultat (före skattemässiga justeringar)", accounting_result),
            ],
            total_assets: ore_to_f64(total_assets),
            total_equity_and_liabilities: ore_to_f64(total_eq_liab),
            accounting_result: ore_to_f64(accounting_result),
        })
    }

    /// Encode UTF-8 text to ISO-8859-1 (Latin-1) bytes as required by Skatteverket SRU & eSKD specs.
    fn encode_iso_8859_1(s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| {
                let cp = c as u32;
                if cp <= 0xFF {
                    cp as u8
                } else {
                    b'?'
                }
            })
            .collect()
    }

    /// Generate official Skatteverket SRU files (INFO.SRU + BLANKETTER.SRU) for NE-bilaga (Enskild Firma).
    /// Returns `(year_str, info_sru_iso8859_1_bytes, blanketter_sru_iso8859_1_bytes)`.
    pub async fn generate_ne_sru_files(
        &self,
        fiscal_year_id: Option<i64>,
    ) -> CoreResult<(String, Vec<u8>, Vec<u8>)> {
        let fy_repo = crate::db::FiscalYearRepository::new(self.pool);
        let fy = match fiscal_year_id {
            Some(id) => fy_repo.get_by_id(id).await?,
            None => fy_repo.get_active().await?.ok_or_else(|| {
                CoreError::Validation("Inget aktivt räkenskapsår att exportera".to_string())
            })?,
        };

        let ne = self.ne_bilaga_summary(Some(fy.id)).await?;
        let settings = SettingsRepository::new(self.pool).get().await?;

        let now = chrono::Utc::now();
        let created_date = now.format("%Y%m%d").to_string();
        let created_time = now.format("%H%M%S").to_string();

        // Normalize personnummer / orgnr to 12 digits (YYYYMMDDXXXX) for Skatteverket SRU
        let digits: String = settings
            .org_number
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let identity = if digits.len() == 12 {
            digits
        } else if digits.len() == 10 {
            let yy: u32 = digits[0..2].parse().unwrap_or(80);
            let century = if yy <= 30 { "20" } else { "19" };
            format!("{}{}", century, digits)
        } else {
            "190001010000".to_string()
        };

        let fy_year = fy.end_date.get(0..4).unwrap_or("2025").to_string();
        let start_compact = fy.start_date.replace('-', "");
        let end_compact = fy.end_date.replace('-', "");

        // 1. INFO.SRU
        let mut info = String::new();
        info.push_str("#DATABESKRIVNING_START\r\n");
        info.push_str("#PRODUKT SRU\r\n");
        info.push_str(&format!("#SKAPAD {} {}\r\n", created_date, created_time));
        info.push_str(&format!("#PROGRAM KonTHR {}\r\n", env!("CARGO_PKG_VERSION")));
        info.push_str("#FILNAMN BLANKETTER.SRU\r\n");
        info.push_str("#DATABESKRIVNING_SLUT\r\n");
        info.push_str("#MEDIELEV_START\r\n");
        info.push_str(&format!("#ORGNR {}\r\n", identity));
        if !settings.company_name.trim().is_empty() {
            info.push_str(&format!("#NAMN {}\r\n", settings.company_name.trim()));
        }
        if !settings.address.trim().is_empty() {
            info.push_str(&format!("#ADRESS {}\r\n", settings.address.trim()));
        }
        if !settings.postal_code.trim().is_empty() {
            info.push_str(&format!("#POSTNR {}\r\n", settings.postal_code.trim()));
        }
        if !settings.city.trim().is_empty() {
            info.push_str(&format!("#POSTORT {}\r\n", settings.city.trim()));
        }
        if !settings.email.trim().is_empty() {
            info.push_str(&format!("#EMAIL {}\r\n", settings.email.trim()));
        }
        info.push_str("#MEDIELEV_SLUT\r\n");

        // 2. BLANKETTER.SRU (NE-<YYYY>P4)
        let mut bl = String::new();
        bl.push_str(&format!("#BLANKETT NE-{}P4\r\n", fy_year));
        bl.push_str(&format!(
            "#IDENTITET {} {} {}\r\n",
            identity, created_date, created_time
        ));
        if !settings.company_name.trim().is_empty() {
            bl.push_str(&format!("#NAMN {}\r\n", settings.company_name.trim()));
        }
        bl.push_str(&format!("#UPPGIFT 7011 {}\r\n", start_compact));
        bl.push_str(&format!("#UPPGIFT 7012 {}\r\n", end_compact));

        for line in ne.balance_lines.iter().chain(ne.income_lines.iter()) {
            let rounded = line.amount.round() as i64;
            if rounded != 0 || line.box_code == "R11" {
                bl.push_str(&format!("#UPPGIFT {} {}\r\n", line.sru_code, rounded));
            }
        }
        bl.push_str("#BLANKETTSLUT\r\n");
        bl.push_str("#FIL_SLUT\r\n");

        Ok((
            fy_year,
            Self::encode_iso_8859_1(&info),
            Self::encode_iso_8859_1(&bl),
        ))
    }

    /// Generate official Skatteverket eSKD XML (v6.0) for uploading Momsdeklaration directly to skatteverket.se
    pub async fn generate_vat_eskd_xml(
        &self,
        fiscal_year_id: Option<i64>,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<(String, String)> {
        let vat = self.vat_report(fiscal_year_id, from_date, to_date).await?;
        let settings = SettingsRepository::new(self.pool).get().await?;

        // Skatteverket expects whole kronor (truncate ören / round down for tax amounts)
        let r05 = vat.total_sales_base.floor() as i64;
        let r10 = vat.outgoing_vat_25.floor() as i64;
        let r11 = vat.outgoing_vat_12.floor() as i64;
        let r12 = vat.outgoing_vat_6.floor() as i64;
        let r20 = vat.eu_goods_purchases.floor() as i64;
        let r21 = vat.eu_services_purchases.floor() as i64;
        let r30 = vat.eu_reverse_charge_vat_25.floor() as i64;
        let r48 = vat.incoming_vat.floor() as i64;
        let r49 = (r10 + r11 + r12 + r30) - r48;

        // Period YYYYMM (from end date of selected range, or YYYY12)
        let period = to_date
            .filter(|d| d.len() >= 7)
            .map(|d| format!("{}{}", &d[0..4], &d[5..7]))
            .unwrap_or_else(|| {
                from_date
                    .filter(|d| d.len() >= 4)
                    .map(|d| format!("{}12", &d[0..4]))
                    .unwrap_or_else(|| format!("{}12", chrono::Utc::now().format("%Y")))
            });

        // Clean OrgNr for Skatteverket (strip spaces; add century prefix if 10 digits)
        let raw_org: String = settings
            .org_number
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '-')
            .collect();
        let org_nr = if raw_org.is_empty() {
            "19000101-0000".to_string()
        } else {
            raw_org
        };

        let mut eu_xml = String::new();
        if r20 != 0 {
            eu_xml.push_str(&format!(
                "    <InkopVaruAnnatEg>{}</InkopVaruAnnatEg>\r\n",
                r20
            ));
        }
        if r21 != 0 {
            eu_xml.push_str(&format!(
                "    <InkopTjanstAnnatEg>{}</InkopTjanstAnnatEg>\r\n",
                r21
            ));
        }
        if r30 != 0 {
            eu_xml.push_str(&format!(
                "    <MomsInkopUtgHog>{}</MomsInkopUtgHog>\r\n",
                r30
            ));
        }

        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\r\n\
<!DOCTYPE eSKDUpload PUBLIC \"-//Skatteverket, Sweden//DTD Skatteverket eSKDUpload-DTD Version 6.0//EN\" \"https://www.skatteverket.se/download/18.3f4496fd14864cc5ac99cb1/1415022101213/eSKDUpload_6p0.dtd\">\r\n\
<eSKDUpload Version=\"6.0\">\r\n\
  <OrgNr>{}</OrgNr>\r\n\
  <Moms>\r\n\
    <Period>{}</Period>\r\n\
    <ForsMomsEjAnnan>{}</ForsMomsEjAnnan>\r\n\
    <MomsUtgHog>{}</MomsUtgHog>\r\n\
    <MomsUtgMedel>{}</MomsUtgMedel>\r\n\
    <MomsUtgLag>{}</MomsUtgLag>\r\n\
{}\
    <MomsIngAvdr>{}</MomsIngAvdr>\r\n\
    <MomsBetala>{}</MomsBetala>\r\n\
  </Moms>\r\n\
</eSKDUpload>\r\n",
            org_nr, period, r05, r10, r11, r12, eu_xml, r48, r49
        );

        let filename = format!("momsdeklaration_{}.xml", period);
        Ok((filename, xml))
    }

    /// One-click VAT settlement voucher (Momsavslut):
    /// Zeroes all non-zero VAT accounts (2610..=2649) for the period against 2650 (Redovisningskonto för moms).
    pub async fn book_vat_settlement(
        &self,
        fiscal_year_id: i64,
        from_date: Option<&str>,
        to_date: Option<&str>,
        booking_date: &str,
    ) -> CoreResult<Verifier> {
        let txs = self
            .load_transactions_filtered(Some(fiscal_year_id), from_date, to_date)
            .await?;

        let mut vat_balances: BTreeMap<i32, (i64, String, i64)> = BTreeMap::new();
        for (acc_id, acc_num, acc_name, _, amt) in txs {
            if (2610..=2649).contains(&acc_num) {
                let ore = parse_sek_to_ore(&amt).unwrap_or(0);
                vat_balances
                    .entry(acc_num)
                    .and_modify(|(_, _, s)| *s += ore)
                    .or_insert((acc_id, acc_name, ore));
            }
        }

        let mut lines = Vec::new();
        let mut net_ore: i64 = 0;

        for (acc_num, (acc_id, acc_name, bal_ore)) in vat_balances {
            if bal_ore == 0 {
                continue;
            }
            // Reverse balance to zero out the VAT account
            let counter_ore = -bal_ore;
            net_ore += counter_ore;
            lines.push(NewVerifierLine {
                account_id: acc_id,
                amount: format_ore_to_sek(counter_ore),
                description: Some(format!("Momsavslut {} {}", acc_num, acc_name)),
            });
        }

        if lines.is_empty() {
            return Err(CoreError::Validation(
                "Inga öppna momsbelopp (2610–2649) att redovisa i vald period".to_string(),
            ));
        }

        let settlement_acc = AccountRepository::new(self.pool)
            .get_or_create(2650, "Redovisningskonto för moms")
            .await?;

        // Closing line to 2650 balances the voucher to 0
        if net_ore != 0 {
            lines.push(NewVerifierLine {
                account_id: settlement_acc.id,
                amount: format_ore_to_sek(-net_ore),
                description: Some(if net_ore > 0 {
                    "Moms att betala till Skatteverket".to_string()
                } else {
                    "Moms att få tillbaka från Skatteverket".to_string()
                }),
            });
        }

        let date = NaiveDate::parse_from_str(booking_date, "%Y-%m-%d")
            .map_err(|_| CoreError::Validation("Ogiltigt bokföringsdatum".to_string()))?;

        let period_label = match (from_date, to_date) {
            (Some(f), Some(t)) => format!("{} – {}", f, t),
            _ => booking_date[..4].to_string(),
        };

        let (ver, _) = VerifierRepository::new(self.pool)
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: date,
                description: format!("Momsredovisning {}", period_label),
                external_reference: Some("Momsdeklaration".to_string()),
                fiscal_year_id: Some(fiscal_year_id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: lines,
            })
            .await?;

        Ok(ver)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{
        initialize_database, AccountRepository, FiscalYearRepository, OpeningBalanceRepository,
        VerifierRepository,
    };
    use crate::models::{
        CreateVerifierWithTransactions, NewFiscalYear, NewVerifierLine, UpsertOpeningBalance,
    };
    use chrono::NaiveDate;

    #[tokio::test]
    async fn test_reports_balance_vat_and_carry_forward() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let fy_repo = FiscalYearRepository::new(&pool);
        let acc_repo = AccountRepository::new(&pool);
        let ob_repo = OpeningBalanceRepository::new(&pool);
        let ver_repo = VerifierRepository::new(&pool);
        let rep_repo = ReportRepository::new(&pool);

        let fy2025 = fy_repo
            .create(NewFiscalYear {
                start_date: "2025-01-01".to_string(),
                end_date: "2025-12-31".to_string(),
                description: "2025".to_string(),
                is_active: true,
            })
            .await
            .unwrap();

        let bank = acc_repo.get_by_number(1930).await.unwrap();
        let equity = acc_repo.get_by_number(2010).await.unwrap();
        let sales25 = acc_repo.get_by_number(3001).await.unwrap();
        let vat_out25 = acc_repo.get_by_number(2611).await.unwrap();
        let it_exp = acc_repo.get_by_number(6540).await.unwrap();
        let vat_in = acc_repo.get_by_number(2641).await.unwrap();

        // Opening balances (#IB): 100,000 SEK in bank, -100,000 SEK equity
        ob_repo
            .upsert(UpsertOpeningBalance {
                fiscal_year_id: fy2025.id,
                account_id: bank.id,
                amount: "100000.00".to_string(),
            })
            .await
            .unwrap();
        ob_repo
            .upsert(UpsertOpeningBalance {
                fiscal_year_id: fy2025.id,
                account_id: equity.id,
                amount: "-100000.00".to_string(),
            })
            .await
            .unwrap();

        // Sale 12,500 SEK inkl. 25% moms
        ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2025, 2, 10).unwrap(),
                description: "Konsultuppdrag".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy2025.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine { account_id: bank.id, amount: "12500.00".to_string(), description: None },
                    NewVerifierLine { account_id: sales25.id, amount: "-10000.00".to_string(), description: None },
                    NewVerifierLine { account_id: vat_out25.id, amount: "-2500.00".to_string(), description: None },
                ],
            })
            .await
            .unwrap();

        // Purchase 2,500 SEK inkl. 25% moms
        ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2025, 3, 5).unwrap(),
                description: "Serverhosting".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy2025.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine { account_id: it_exp.id, amount: "2000.00".to_string(), description: None },
                    NewVerifierLine { account_id: vat_in.id, amount: "500.00".to_string(), description: None },
                    NewVerifierLine { account_id: bank.id, amount: "-2500.00".to_string(), description: None },
                ],
            })
            .await
            .unwrap();

        // Income Statement: 10,000 rev - 2,000 exp = 8,000 net income
        let inc = rep_repo.income_statement(Some(fy2025.id), None, None).await.unwrap();
        assert_eq!(inc.total_revenue, 10000.0);
        assert_eq!(inc.total_expenses, 2000.0);
        assert_eq!(inc.net_income, 8000.0);

        // Balance Sheet: Bank = 110,000; Equity = 100,000 + 8,000 result; VAT net liability = 2,000 => Balanced!
        let bs = rep_repo.balance_sheet(Some(fy2025.id), None).await.unwrap();
        assert!(bs.is_balanced);
        assert_eq!(bs.total_assets, 110000.0);
        assert_eq!(bs.calculated_result, 8000.0);
        assert_eq!(bs.total_equity_and_liabilities, 110000.0);

        // VAT Report: 2,500 out - 500 in = 2,000 to pay
        let vat = rep_repo.vat_report(Some(fy2025.id), None, None).await.unwrap();
        assert_eq!(vat.outgoing_vat_25, 2500.0);
        assert_eq!(vat.incoming_vat, 500.0);
        assert_eq!(vat.net_vat, 2000.0);

        // General Ledger for Bank: IB 100,000 -> +12,500 -> -2,500 = 110,000
        let gl = rep_repo.general_ledger(bank.id, Some(fy2025.id), None, None).await.unwrap();
        assert_eq!(gl.opening_balance, 100000.0);
        assert_eq!(gl.entries.len(), 2);
        assert_eq!(gl.closing_balance, 110000.0);

        // Carry forward into 2026
        let fy2026 = fy_repo
            .create(NewFiscalYear {
                start_date: "2026-01-01".to_string(),
                end_date: "2026-12-31".to_string(),
                description: "2026".to_string(),
                is_active: false,
            })
            .await
            .unwrap();
        let count = fy_repo.carry_forward_balances(fy2025.id, fy2026.id).await.unwrap();
        assert!(count >= 3);
        let bs2026 = rep_repo.balance_sheet(Some(fy2026.id), None).await.unwrap();
        assert!(bs2026.is_balanced);
        assert_eq!(bs2026.total_assets, 110000.0);
    }

    #[tokio::test]
    async fn test_eu_reverse_charge_vat_and_ne_sru_export() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let fy_repo = FiscalYearRepository::new(&pool);
        let acc_repo = AccountRepository::new(&pool);
        let ver_repo = VerifierRepository::new(&pool);
        let rep_repo = ReportRepository::new(&pool);

        let fy2025 = fy_repo
            .create(NewFiscalYear {
                start_date: "2025-01-01".to_string(),
                end_date: "2025-12-31".to_string(),
                description: "2025".to_string(),
                is_active: true,
            })
            .await
            .unwrap();

        let bank = acc_repo.get_by_number(1930).await.unwrap();
        let eu_svc = acc_repo.get_by_number(4535).await.unwrap();
        let vat_eu_out = acc_repo.get_by_number(2614).await.unwrap();
        let vat_eu_in = acc_repo.get_by_number(2645).await.unwrap();
        let sales25 = acc_repo.get_by_number(3001).await.unwrap();
        let vat_out25 = acc_repo.get_by_number(2611).await.unwrap();

        // Standard Swedish sale: 10,000 + 2,500 VAT
        ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2025, 4, 1).unwrap(),
                description: "Svensk konsultintäkt".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy2025.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine { account_id: bank.id, amount: "12500.00".to_string(), description: None },
                    NewVerifierLine { account_id: sales25.id, amount: "-10000.00".to_string(), description: None },
                    NewVerifierLine { account_id: vat_out25.id, amount: "-2500.00".to_string(), description: None },
                ],
            })
            .await
            .unwrap();

        // EU reverse-charge service purchase: 1,000 kr (Hetzner/Cloudflare) -> +250 on 2614 (Ruta 30) and +250 on 2645 (Ruta 48)
        ver_repo
            .create_with_transactions(CreateVerifierWithTransactions {
                series: "A".to_string(),
                number: None,
                transaction_date: NaiveDate::from_ymd_opt(2025, 5, 1).unwrap(),
                description: "Hetzner EU hosting".to_string(),
                external_reference: None,
                fiscal_year_id: Some(fy2025.id),
                paperless_doc_id: None,
                paperless_doc_title: None,
                transactions: vec![
                    NewVerifierLine { account_id: eu_svc.id, amount: "1000.00".to_string(), description: None },
                    NewVerifierLine { account_id: vat_eu_in.id, amount: "250.00".to_string(), description: None },
                    NewVerifierLine { account_id: vat_eu_out.id, amount: "-250.00".to_string(), description: None },
                    NewVerifierLine { account_id: bank.id, amount: "-1000.00".to_string(), description: None },
                ],
            })
            .await
            .unwrap();

        // Verify VAT report separates Ruta 10 (2,500) and Ruta 30 (250) with no double counting
        let vat = rep_repo.vat_report(Some(fy2025.id), None, None).await.unwrap();
        assert_eq!(vat.outgoing_vat_25, 2500.0);
        assert_eq!(vat.eu_services_purchases, 1000.0);
        assert_eq!(vat.eu_reverse_charge_vat_25, 250.0);
        assert_eq!(vat.incoming_vat, 250.0);
        assert_eq!(vat.total_outgoing_vat, 2750.0);
        assert_eq!(vat.net_vat, 2500.0); // EU reverse charge nets to 0!

        // Verify eSKD XML contains Ruta 21 & Ruta 30
        let (_, xml) = rep_repo
            .generate_vat_eskd_xml(Some(fy2025.id), None, None)
            .await
            .unwrap();
        assert!(xml.contains("<InkopTjanstAnnatEg>1000</InkopTjanstAnnatEg>"));
        assert!(xml.contains("<MomsInkopUtgHog>250</MomsInkopUtgHog>"));
        assert!(xml.contains("<MomsBetala>2500</MomsBetala>"));

        // Verify SRU export generates valid INFO.SRU & BLANKETTER.SRU
        let (year, info_bytes, bl_bytes) = rep_repo
            .generate_ne_sru_files(Some(fy2025.id))
            .await
            .unwrap();
        assert_eq!(year, "2025");
        let info_str: String = info_bytes.iter().map(|&b| b as char).collect();
        let bl_str: String = bl_bytes.iter().map(|&b| b as char).collect();
        assert!(info_str.contains("#DATABESKRIVNING_START"));
        assert!(info_str.contains("#FILNAMN BLANKETTER.SRU"));
        assert!(info_str.contains("#MEDIELEV_SLUT"));
        assert!(bl_str.contains("#BLANKETT NE-2025P4"));
        assert!(bl_str.contains("#UPPGIFT 7011 20250101"));
        assert!(bl_str.contains("#UPPGIFT 7012 20251231"));
        assert!(bl_str.contains("#UPPGIFT 7400 10000")); // R1 sales
        assert!(bl_str.contains("#UPPGIFT 7500 1000")); // R5 EU service (4535)
        assert!(bl_str.contains("#UPPGIFT 7440 9000")); // R11 net result
        assert!(bl_str.contains("#BLANKETTSLUT"));
        assert!(bl_str.contains("#FIL_SLUT"));
    }
}
