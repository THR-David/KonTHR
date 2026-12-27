use crate::models::{Attachment, NewAttachment};
use crate::{CoreError, CoreResult};
use sqlx::SqlitePool;

pub struct AttachmentRepository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> AttachmentRepository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, item: NewAttachment) -> CoreResult<Attachment> {
        let result = sqlx::query_as::<_, Attachment>(
            r#"
            INSERT INTO attachments (verifier_id, filename, content_type, storage_path, size_bytes)
            VALUES (?, ?, ?, ?, ?)
            RETURNING *
            "#,
        )
        .bind(item.verifier_id)
        .bind(&item.filename)
        .bind(&item.content_type)
        .bind(&item.storage_path)
        .bind(item.size_bytes)
        .fetch_one(self.pool)
        .await?;

        Ok(result)
    }

    pub async fn list_by_verifier(&self, verifier_id: i64) -> CoreResult<Vec<Attachment>> {
        let rows = sqlx::query_as::<_, Attachment>(
            "SELECT * FROM attachments WHERE verifier_id = ? ORDER BY created_at DESC",
        )
        .bind(verifier_id)
        .fetch_all(self.pool)
        .await?;

        Ok(rows)
    }

    pub async fn get_by_id(&self, id: i64) -> CoreResult<Attachment> {
        let row = sqlx::query_as::<_, Attachment>("SELECT * FROM attachments WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Bilaga {} hittades inte", id)))?;

        Ok(row)
    }

    pub async fn delete(&self, id: i64) -> CoreResult<Attachment> {
        let existing = self.get_by_id(id).await?;
        sqlx::query("DELETE FROM attachments WHERE id = ?")
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(existing)
    }
}
