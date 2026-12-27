use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::{fmt, str::FromStr};

/// Account type following Swedish BAS accounting principles
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "TEXT")]
pub enum AccountType {
    /// Tillgångar (Assets) - 1000-1999
    Asset,
    /// Skulder (Liabilities) - 2100-2999
    Liability,
    /// Eget kapital (Equity) - 2000-2099
    Equity,
    /// Intäkter (Revenue) - 3000-3999 (and 83xx financial income)
    Revenue,
    /// Kostnader (Expenses) - 4000-8999
    Expense,
}

impl AccountType {
    /// Determine account type from BAS account number
    pub fn from_account_number(number: i32) -> Self {
        match number {
            1000..=1999 => AccountType::Asset,
            2000..=2099 => AccountType::Equity,
            2100..=2999 => AccountType::Liability,
            3000..=3999 => AccountType::Revenue,
            8300..=8399 => AccountType::Revenue,
            _ => AccountType::Expense,
        }
    }
}

impl TryFrom<String> for AccountType {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "Asset" => Ok(AccountType::Asset),
            "Liability" => Ok(AccountType::Liability),
            "Equity" => Ok(AccountType::Equity),
            "Revenue" => Ok(AccountType::Revenue),
            "Expense" => Ok(AccountType::Expense),
            _ => Err(format!("Invalid account type: {}", value)),
        }
    }
}

impl fmt::Display for AccountType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            AccountType::Asset => "Asset",
            AccountType::Liability => "Liability",
            AccountType::Equity => "Equity",
            AccountType::Revenue => "Revenue",
            AccountType::Expense => "Expense",
        };
        write!(f, "{}", s)
    }
}

impl FromStr for AccountType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Asset" => Ok(AccountType::Asset),
            "Liability" => Ok(AccountType::Liability),
            "Equity" => Ok(AccountType::Equity),
            "Revenue" => Ok(AccountType::Revenue),
            "Expense" => Ok(AccountType::Expense),
            _ => Err(format!("Invalid account type: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: i64,
    pub account_number: i32,
    pub name: String,
    #[sqlx(try_from = "String")]
    pub account_type: AccountType,
    pub description: Option<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    pub account_number: i32,
    pub name: String,
    #[serde(default)]
    pub account_type: Option<AccountType>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAccount {
    pub name: Option<String>,
    pub description: Option<String>,
    pub active: Option<bool>,
}
