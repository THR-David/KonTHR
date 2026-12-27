use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// FiscalYear (Räkenskapsår) - Represents an accounting period
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct FiscalYear {
    pub id: i64,
    pub start_date: String,
    pub end_date: String,
    pub description: String,
    pub is_active: bool,
    pub is_closed: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl FiscalYear {
    pub fn contains_date(&self, date: &str) -> Result<bool, String> {
        let check_date = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|e| format!("Invalid date format: {}", e))?;
        let start = NaiveDate::parse_from_str(&self.start_date, "%Y-%m-%d")
            .map_err(|e| format!("Invalid start_date: {}", e))?;
        let end = NaiveDate::parse_from_str(&self.end_date, "%Y-%m-%d")
            .map_err(|e| format!("Invalid end_date: {}", e))?;

        Ok(check_date >= start && check_date <= end)
    }

    pub fn display_label(&self) -> String {
        format!("{} - {}", self.start_date, self.end_date)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewFiscalYear {
    pub start_date: String,
    pub end_date: String,
    pub description: String,
    #[serde(default)]
    pub is_active: bool,
}

impl NewFiscalYear {
    pub fn validate(&self) -> Result<(), String> {
        let start = NaiveDate::parse_from_str(&self.start_date, "%Y-%m-%d")
            .map_err(|e| format!("Invalid start_date format: {}", e))?;
        let end = NaiveDate::parse_from_str(&self.end_date, "%Y-%m-%d")
            .map_err(|e| format!("Invalid end_date format: {}", e))?;

        if start >= end {
            return Err("Startdatum måste vara före slutdatum".to_string());
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFiscalYear {
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
    pub is_closed: Option<bool>,
}
