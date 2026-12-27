use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: i64,
    pub verifier_id: i64,
    pub filename: String,
    pub content_type: String,
    pub storage_path: String,
    pub size_bytes: i64,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewAttachment {
    pub verifier_id: i64,
    pub filename: String,
    pub content_type: String,
    pub storage_path: String,
    pub size_bytes: i64,
}
