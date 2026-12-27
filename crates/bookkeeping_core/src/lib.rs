pub mod bank_csv;
pub mod db;
pub mod models;
pub mod money;
pub mod sie;

pub use db::*;
pub use models::*;
pub use money::*;

/// Core error type for the bookkeeping application
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("SIE parsing error: {0}")]
    SieParsing(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
