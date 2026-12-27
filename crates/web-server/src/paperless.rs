use bookkeeping_core::db::{SettingsRepository, VerifierRepository};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct PaperlessConfig {
    pub url: String,
    pub token: String,
    pub inbox_tag: String,
    pub booked_tag: String,
}

impl PaperlessConfig {
    pub fn is_configured(&self) -> bool {
        !self.url.trim().is_empty() && !self.token.trim().is_empty()
    }
}

pub async fn resolve_paperless_config(pool: &SqlitePool) -> anyhow::Result<PaperlessConfig> {
    let settings = SettingsRepository::new(pool).get().await?;

    let url = if !settings.paperless_url.trim().is_empty() {
        settings.paperless_url
    } else {
        std::env::var("PAPERLESS_URL").unwrap_or_default()
    }
    .trim()
    .trim_end_matches('/')
    .to_string();

    let token = if !settings.paperless_token.trim().is_empty() {
        settings.paperless_token
    } else {
        std::env::var("PAPERLESS_TOKEN").unwrap_or_default()
    }
    .trim()
    .to_string();

    let inbox_tag = if !settings.paperless_inbox_tag.trim().is_empty() {
        settings.paperless_inbox_tag
    } else {
        std::env::var("PAPERLESS_INBOX_TAG").unwrap_or_default()
    }
    .trim()
    .to_string();

    let booked_tag = if !settings.paperless_booked_tag.trim().is_empty() {
        settings.paperless_booked_tag
    } else {
        std::env::var("PAPERLESS_BOOKED_TAG").unwrap_or_else(|_| "bokförd".to_string())
    }
    .trim()
    .to_string();

    Ok(PaperlessConfig {
        url,
        token,
        inbox_tag,
        booked_tag,
    })
}

pub fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .expect("Failed to build reqwest client")
}

#[derive(Debug, Deserialize)]
struct PaperlessPaged<T> {
    count: i64,
    results: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct RawPaperlessTag {
    id: i64,
    name: String,
    #[serde(default)]
    color: String,
}

#[derive(Debug, Deserialize)]
struct RawPaperlessCorrespondent {
    id: i64,
    name: String,
}

#[derive(Debug, Deserialize)]
struct RawPaperlessDoc {
    id: i64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    created: String,
    #[serde(default)]
    created_date: Option<String>,
    #[serde(default)]
    added: String,
    #[serde(default)]
    correspondent: Option<i64>,
    #[serde(default)]
    tags: Vec<i64>,
    #[serde(default)]
    original_file_name: Option<String>,
    #[serde(default)]
    archive_serial_number: Option<i64>,
    #[serde(default)]
    content: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperlessTagInfo {
    pub id: i64,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperlessStatusResponse {
    pub configured: bool,
    pub connected: bool,
    pub url: String,
    pub document_count: i64,
    pub tags: Vec<PaperlessTagInfo>,
    pub inbox_tag: String,
    pub booked_tag: String,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookedVerifierRef {
    pub id: i64,
    pub series: String,
    pub number: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperlessDocumentItem {
    pub id: i64,
    pub title: String,
    pub created_date: String,
    pub added: String,
    pub correspondent_name: Option<String>,
    pub tag_names: Vec<String>,
    pub original_file_name: Option<String>,
    pub archive_serial_number: Option<i64>,
    pub snippet: Option<String>,
    pub booked_verifier: Option<BookedVerifierRef>,
    pub external_url: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperlessDocumentsResponse {
    pub count: i64,
    pub results: Vec<PaperlessDocumentItem>,
}

pub async fn fetch_status(
    client: &reqwest::Client,
    cfg: &PaperlessConfig,
) -> PaperlessStatusResponse {
    if !cfg.is_configured() {
        return PaperlessStatusResponse {
            configured: false,
            connected: false,
            url: cfg.url.clone(),
            document_count: 0,
            tags: Vec::new(),
            inbox_tag: cfg.inbox_tag.clone(),
            booked_tag: cfg.booked_tag.clone(),
            error: Some("Paperless-ngx URL och API-token är inte konfigurerade".to_string()),
        };
    }

    let docs_url = format!("{}/api/documents/?page_size=1", cfg.url);
    let resp = client
        .get(&docs_url)
        .header("Authorization", format!("Token {}", cfg.token))
        .send()
        .await;

    match resp {
        Ok(r) if r.status().is_success() => {
            let count = r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v.get("count").and_then(|c| c.as_i64()))
                .unwrap_or(0);

            let tags = fetch_tags(client, cfg)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|t| PaperlessTagInfo {
                    id: t.id,
                    name: t.name,
                    color: t.color,
                })
                .collect();

            PaperlessStatusResponse {
                configured: true,
                connected: true,
                url: cfg.url.clone(),
                document_count: count,
                tags,
                inbox_tag: cfg.inbox_tag.clone(),
                booked_tag: cfg.booked_tag.clone(),
                error: None,
            }
        }
        Ok(r) => PaperlessStatusResponse {
            configured: true,
            connected: false,
            url: cfg.url.clone(),
            document_count: 0,
            tags: Vec::new(),
            inbox_tag: cfg.inbox_tag.clone(),
            booked_tag: cfg.booked_tag.clone(),
            error: Some(format!(
                "Paperless-ngx svarade med HTTP {} — kontrollera API-token",
                r.status()
            )),
        },
        Err(e) => PaperlessStatusResponse {
            configured: true,
            connected: false,
            url: cfg.url.clone(),
            document_count: 0,
            tags: Vec::new(),
            inbox_tag: cfg.inbox_tag.clone(),
            booked_tag: cfg.booked_tag.clone(),
            error: Some(format!("Kunde inte ansluta till Paperless-ngx: {}", e)),
        },
    }
}

async fn fetch_tags(
    client: &reqwest::Client,
    cfg: &PaperlessConfig,
) -> anyhow::Result<Vec<RawPaperlessTag>> {
    let resp = client
        .get(format!("{}/api/tags/?page_size=500", cfg.url))
        .header("Authorization", format!("Token {}", cfg.token))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let paged: PaperlessPaged<RawPaperlessTag> = resp.json().await?;
    Ok(paged.results)
}

async fn fetch_correspondents(
    client: &reqwest::Client,
    cfg: &PaperlessConfig,
) -> anyhow::Result<HashMap<i64, String>> {
    let resp = client
        .get(format!("{}/api/correspondents/?page_size=500", cfg.url))
        .header("Authorization", format!("Token {}", cfg.token))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(HashMap::new());
    }
    let paged: PaperlessPaged<RawPaperlessCorrespondent> = resp.json().await?;
    Ok(paged.results.into_iter().map(|c| (c.id, c.name)).collect())
}

pub async fn fetch_documents(
    client: &reqwest::Client,
    pool: &SqlitePool,
    cfg: &PaperlessConfig,
    query: Option<&str>,
    tag_name: Option<&str>,
    unbooked_only: bool,
    page: u32,
) -> anyhow::Result<PaperlessDocumentsResponse> {
    if !cfg.is_configured() {
        anyhow::bail!("Paperless-ngx är inte konfigurerad (gå till Inställningar)");
    }

    let tags = fetch_tags(client, cfg).await.unwrap_or_default();
    let tag_map: HashMap<i64, String> = tags.iter().map(|t| (t.id, t.name.clone())).collect();
    let correspondents = fetch_correspondents(client, cfg).await.unwrap_or_default();

    let mut url = url::Url::parse(&format!("{}/api/documents/", cfg.url))?;
    {
        let mut qp = url.query_pairs_mut();
        qp.append_pair("ordering", "-created");
        qp.append_pair("page", &page.max(1).to_string());
        qp.append_pair("page_size", if unbooked_only { "250" } else { "50" });

        if let Some(q) = query {
            if !q.trim().is_empty() {
                qp.append_pair("query", q.trim());
            }
        }

        // Filter by tag name if provided
        if let Some(tn) = tag_name {
            let trimmed = tn.trim();
            if !trimmed.is_empty() {
                if let Some(tag) = tags
                    .iter()
                    .find(|t| t.name.eq_ignore_ascii_case(trimmed))
                {
                    qp.append_pair("tags__id__all", &tag.id.to_string());
                }
            }
        }
    }

    let resp = client
        .get(url)
        .header("Authorization", format!("Token {}", cfg.token))
        .send()
        .await?;

    if !resp.status().is_success() {
        anyhow::bail!("Paperless-ngx fel: HTTP {}", resp.status());
    }

    let paged: PaperlessPaged<RawPaperlessDoc> = resp.json().await?;
    let booked_map = VerifierRepository::new(pool)
        .list_booked_paperless_docs()
        .await?;

    let mut items: Vec<PaperlessDocumentItem> = paged
        .results
        .into_iter()
        .map(|doc| {
            let created_date = doc
                .created_date
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| doc.created.chars().take(10).collect());

            let correspondent_name = doc
                .correspondent
                .and_then(|cid| correspondents.get(&cid).cloned());

            let tag_names = doc
                .tags
                .iter()
                .filter_map(|tid| tag_map.get(tid).cloned())
                .collect();

            let snippet = doc.content.map(|c| {
                let compact = c.split_whitespace().collect::<Vec<_>>().join(" ");
                compact.chars().take(220).collect()
            });

            let booked_verifier = booked_map.get(&doc.id).map(|(vid, series, number)| {
                BookedVerifierRef {
                    id: *vid,
                    series: series.clone(),
                    number: *number,
                }
            });

            PaperlessDocumentItem {
                id: doc.id,
                title: doc.title,
                created_date,
                added: doc.added,
                correspondent_name,
                tag_names,
                original_file_name: doc.original_file_name,
                archive_serial_number: doc.archive_serial_number,
                snippet,
                booked_verifier,
                external_url: format!("{}/documents/{}/details", cfg.url, doc.id),
            }
        })
        .collect();

    if unbooked_only {
        items.retain(|d| d.booked_verifier.is_none());
    }

    Ok(PaperlessDocumentsResponse {
        count: if unbooked_only {
            items.len() as i64
        } else {
            paged.count
        },
        results: items,
    })
}

#[derive(Debug, Clone)]
pub struct PaperlessFullDocument {
    #[allow(dead_code)]
    pub id: i64,
    pub title: String,
    pub created_date: String,
    pub correspondent_name: Option<String>,
    pub tag_names: Vec<String>,
    pub content: String,
}

pub async fn fetch_single_document(
    client: &reqwest::Client,
    cfg: &PaperlessConfig,
    doc_id: i64,
) -> anyhow::Result<PaperlessFullDocument> {
    if !cfg.is_configured() {
        anyhow::bail!("Paperless-ngx är inte konfigurerad");
    }

    let resp = client
        .get(format!("{}/api/documents/{}/", cfg.url, doc_id))
        .header("Authorization", format!("Token {}", cfg.token))
        .send()
        .await?;

    if !resp.status().is_success() {
        anyhow::bail!("Paperless-ngx svarade HTTP {}", resp.status());
    }

    let doc: RawPaperlessDoc = resp.json().await?;
    let tags = fetch_tags(client, cfg).await.unwrap_or_default();
    let tag_map: HashMap<i64, String> = tags.into_iter().map(|t| (t.id, t.name)).collect();
    let correspondents = fetch_correspondents(client, cfg).await.unwrap_or_default();

    let created_date = doc
        .created_date
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| doc.created.chars().take(10).collect());

    Ok(PaperlessFullDocument {
        id: doc.id,
        title: doc.title,
        created_date,
        correspondent_name: doc
            .correspondent
            .and_then(|cid| correspondents.get(&cid).cloned()),
        tag_names: doc
            .tags
            .iter()
            .filter_map(|tid| tag_map.get(tid).cloned())
            .collect(),
        content: doc.content.unwrap_or_default(),
    })
}

pub async fn proxy_document_binary(
    client: &reqwest::Client,
    cfg: &PaperlessConfig,
    doc_id: i64,
    endpoint: &str, // "thumb" or "preview"
) -> anyhow::Result<(String, Vec<u8>)> {
    if !cfg.is_configured() {
        anyhow::bail!("Paperless-ngx är inte konfigurerad");
    }

    let url = format!("{}/api/documents/{}/{}/", cfg.url, doc_id, endpoint);
    let resp = client
        .get(&url)
        .header("Authorization", format!("Token {}", cfg.token))
        .send()
        .await?;

    if !resp.status().is_success() {
        anyhow::bail!("Paperless-ngx svarade HTTP {}", resp.status());
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(if endpoint == "thumb" {
            "image/webp"
        } else {
            "application/pdf"
        })
        .to_string();

    let bytes = resp.bytes().await?.to_vec();
    Ok((content_type, bytes))
}

/// Tag a Paperless-ngx document with the configured `booked_tag` (creating it if needed)
/// and remove `inbox_tag` if configured.
pub async fn mark_document_booked(
    client: &reqwest::Client,
    cfg: &PaperlessConfig,
    doc_id: i64,
) -> anyhow::Result<()> {
    if !cfg.is_configured() || cfg.booked_tag.trim().is_empty() {
        return Ok(());
    }

    let tags = fetch_tags(client, cfg).await.unwrap_or_default();

    // Find or create booked tag
    let booked_tag_id = if let Some(existing) = tags
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(&cfg.booked_tag))
    {
        existing.id
    } else {
        let create_resp = client
            .post(format!("{}/api/tags/", cfg.url))
            .header("Authorization", format!("Token {}", cfg.token))
            .json(&serde_json::json!({
                "name": cfg.booked_tag,
                "color": "#10b981"
            }))
            .send()
            .await?;
        if !create_resp.status().is_success() {
            anyhow::bail!("Kunde inte skapa tagg '{}' i Paperless-ngx", cfg.booked_tag);
        }
        let created: RawPaperlessTag = create_resp.json().await?;
        created.id
    };

    let inbox_tag_id = if !cfg.inbox_tag.is_empty() {
        tags.iter()
            .find(|t| t.name.eq_ignore_ascii_case(&cfg.inbox_tag))
            .map(|t| t.id)
    } else {
        None
    };

    // Fetch current document tags
    let doc_resp = client
        .get(format!("{}/api/documents/{}/", cfg.url, doc_id))
        .header("Authorization", format!("Token {}", cfg.token))
        .send()
        .await?;
    if !doc_resp.status().is_success() {
        anyhow::bail!("Kunde inte hämta dokument {} från Paperless-ngx", doc_id);
    }
    let doc: RawPaperlessDoc = doc_resp.json().await?;

    let mut new_tags = doc.tags;
    if !new_tags.contains(&booked_tag_id) {
        new_tags.push(booked_tag_id);
    }
    if let Some(inbox_id) = inbox_tag_id {
        if inbox_id != booked_tag_id {
            new_tags.retain(|&id| id != inbox_id);
        }
    }

    let patch_resp = client
        .patch(format!("{}/api/documents/{}/", cfg.url, doc_id))
        .header("Authorization", format!("Token {}", cfg.token))
        .json(&serde_json::json!({ "tags": new_tags }))
        .send()
        .await?;

    if !patch_resp.status().is_success() {
        anyhow::bail!(
            "Kunde inte uppdatera taggar i Paperless-ngx (HTTP {})",
            patch_resp.status()
        );
    }

    Ok(())
}
