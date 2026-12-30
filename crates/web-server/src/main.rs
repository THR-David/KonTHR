mod auth;
mod autofill;
mod paperless;

use auth::{auth_status, login, logout, require_auth_middleware, AuthConfig};
use autofill::{suggest_verifier_from_paperless, AutofillSuggestion};
use axum::{
    extract::{DefaultBodyLimit, FromRef, Multipart, Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    middleware,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use bookkeeping_core::{
    db::{
        initialize_database, AccountRepository, AttachmentRepository, BalanceSheet,
        BankImportSummary, BankOverview, BankRepository, BankRule, CustomerRepository,
        FiscalYearClosingStatus, FiscalYearRepository, GeneralLedger, IncomeStatement,
        InvoiceRepository, MileageRepository, MileageTrip, MonthlyPoint, NeBilagaReport,
        NewMileageTrip, OpeningBalanceRepository, ReportRepository, SettingsRepository,
        TemplateRepository, TransactionRepository, TrialBalance, UpsertBankRule, VatReport,
        VerifierListFilter, VerifierRepository,
    },
    models::{
        Account, Attachment, CompanySettings, CreateInvoicePayload,
        CreateTemplateFromVerifierPayload, CreateVerifierWithTransactions, Customer, FiscalYear,
        Invoice, MarkInvoicePaidPayload, NewAccount, NewAttachment, NewCustomer, NewFiscalYear,
        NewTransaction, NewVerifier, NewVerifierLine, OpeningBalance, OpeningBalanceWithAccount,
        Transaction, UpdateAccount, UpdateCompanySettings, UpdateCustomer, UpdateFiscalYear,
        UpdateTransaction, UpdateVerifier, UpsertOpeningBalance, UpsertVerifierTemplate, Verifier,
        VerifierSummary, VerifierTemplate,
    },
    sie::{export_sie4_from_db, import_sie4_into_db, SieImportSummary},
};
use chrono::Utc;
use paperless::{
    build_http_client, fetch_documents, fetch_single_document, fetch_status, mark_document_booked,
    proxy_document_binary, resolve_paperless_config, PaperlessDocumentsResponse,
    PaperlessStatusResponse,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use tokio::io::AsyncWriteExt;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tracing::{info, warn};

#[derive(Clone)]
struct SharedState {
    pool_slot: Arc<RwLock<SqlitePool>>,
    restore_lock: Arc<tokio::sync::Mutex<()>>,
    database_url: String,
    db_file_path: PathBuf,
    http_client: reqwest::Client,
    data_dir: PathBuf,
}

#[derive(Clone)]
struct AppState {
    pool: Arc<SqlitePool>,
    http_client: reqwest::Client,
    data_dir: PathBuf,
}

impl FromRef<SharedState> for AppState {
    fn from_ref(shared: &SharedState) -> Self {
        let pool = shared.pool_slot.read().unwrap().clone();
        Self {
            pool: Arc::new(pool),
            http_client: shared.http_client.clone(),
            data_dir: shared.data_dir.clone(),
        }
    }
}

struct AppError(anyhow::Error);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let msg = self.0.to_string();
        let status = if msg.contains("Validation error") || msg.contains("balanserar inte") {
            StatusCode::BAD_REQUEST
        } else if msg.contains("Not found") || msg.contains("hittades inte") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        (status, msg).into_response()
    }
}

impl<E> From<E> for AppError
where
    E: Into<anyhow::Error>,
{
    fn from(err: E) -> Self {
        Self(err.into())
    }
}

// ===== Health & Init =====

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthResponse {
    status: String,
    version: String,
    db_ok: bool,
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    let db_ok = sqlx::query("SELECT 1").execute(&*state.pool).await.is_ok();
    Json(HealthResponse {
        status: if db_ok { "ok" } else { "degraded" }.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        db_ok,
    })
}

async fn initialize_db() -> Json<String> {
    Json("Database ready".to_string())
}

// ===== Settings =====

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsResponse {
    #[serde(flatten)]
    settings: CompanySettings,
    paperless_token_configured: bool,
    paperless_env_configured: bool,
}

async fn get_settings(State(state): State<AppState>) -> Result<Json<SettingsResponse>, AppError> {
    let mut settings = SettingsRepository::new(&*state.pool).get().await?;
    let env_url = std::env::var("PAPERLESS_URL").unwrap_or_default();
    let env_token = std::env::var("PAPERLESS_TOKEN").unwrap_or_default();
    let paperless_env_configured = !env_url.is_empty() && !env_token.is_empty();
    let paperless_token_configured = !settings.paperless_token.is_empty() || !env_token.is_empty();

    if settings.paperless_url.is_empty() && !env_url.is_empty() {
        settings.paperless_url = env_url;
    }
    // Never return raw secret token to browser
    settings.paperless_token = String::new();

    Ok(Json(SettingsResponse {
        settings,
        paperless_token_configured,
        paperless_env_configured,
    }))
}

async fn update_settings(
    State(state): State<AppState>,
    Json(mut update): Json<UpdateCompanySettings>,
) -> Result<Json<SettingsResponse>, AppError> {
    // If frontend leaves token blank, keep existing stored token
    if let Some(ref tok) = update.paperless_token {
        if tok.trim().is_empty() {
            update.paperless_token = None;
        }
    }
    let _ = SettingsRepository::new(&*state.pool).update(update).await?;
    get_settings(State(state)).await
}

// ===== Verifiers =====

#[derive(Deserialize)]
struct VerifierListQuery {
    fiscal_year_id: Option<i64>,
    series: Option<String>,
    from_date: Option<String>,
    to_date: Option<String>,
    search: Option<String>,
}

async fn list_verifiers(
    State(state): State<AppState>,
    Query(q): Query<VerifierListQuery>,
) -> Result<Json<Vec<VerifierSummary>>, AppError> {
    let repo = VerifierRepository::new(&*state.pool);
    let result = repo
        .list_with_summary(VerifierListFilter {
            fiscal_year_id: q.fiscal_year_id,
            series: q.series,
            from_date: q.from_date,
            to_date: q.to_date,
            search: q.search,
        })
        .await?;
    Ok(Json(result))
}

async fn create_verifier(
    State(state): State<AppState>,
    Json(verifier): Json<NewVerifier>,
) -> Result<Json<Verifier>, AppError> {
    let repo = VerifierRepository::new(&*state.pool);
    let result = repo.create(verifier).await?;
    Ok(Json(result))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatedVerifierResponse {
    verifier: Verifier,
    transactions: Vec<Transaction>,
}

async fn create_verifier_full(
    State(state): State<AppState>,
    Json(payload): Json<CreateVerifierWithTransactions>,
) -> Result<Json<CreatedVerifierResponse>, AppError> {
    let paperless_doc_id = payload.paperless_doc_id;
    let repo = VerifierRepository::new(&*state.pool);
    let (verifier, transactions) = repo.create_with_transactions(payload).await?;

    // Best-effort auto-tag in Paperless-ngx if a document was linked
    if let Some(doc_id) = paperless_doc_id {
        if let Ok(cfg) = resolve_paperless_config(&state.pool).await {
            if cfg.is_configured() && !cfg.booked_tag.is_empty() {
                if let Err(e) = mark_document_booked(&state.http_client, &cfg, doc_id).await {
                    warn!("Could not auto-tag Paperless doc {}: {}", doc_id, e);
                }
            }
        }
    }

    Ok(Json(CreatedVerifierResponse {
        verifier,
        transactions,
    }))
}

async fn get_verifier(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Verifier>, AppError> {
    let repo = VerifierRepository::new(&*state.pool);
    Ok(Json(repo.get_by_id(id).await?))
}

async fn update_verifier(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(update): Json<UpdateVerifier>,
) -> Result<Json<Verifier>, AppError> {
    let repo = VerifierRepository::new(&*state.pool);
    Ok(Json(repo.update(id, update).await?))
}

async fn delete_verifier(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let repo = VerifierRepository::new(&*state.pool);
    repo.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, Default)]
struct ReverseRequest {
    reason: Option<String>,
}

async fn reverse_verifier(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    payload: Option<Json<ReverseRequest>>,
) -> Result<Json<CreatedVerifierResponse>, AppError> {
    let reason = payload.and_then(|p| p.0.reason);
    let repo = VerifierRepository::new(&*state.pool);
    let (verifier, transactions) = repo.reverse_verifier(id, reason).await?;
    Ok(Json(CreatedVerifierResponse {
        verifier,
        transactions,
    }))
}

#[derive(Deserialize)]
struct NextNumberQuery {
    series: String,
    fiscal_year_id: Option<i64>,
}

async fn get_next_verifier_number(
    State(state): State<AppState>,
    Query(query): Query<NextNumberQuery>,
) -> Result<Json<i32>, AppError> {
    let repo = VerifierRepository::new(&*state.pool);
    Ok(Json(
        repo.get_next_number(&query.series, query.fiscal_year_id)
            .await?,
    ))
}

// ===== Local Attachments (fallback when receipt is not in Paperless-ngx) =====

async fn list_attachments(
    State(state): State<AppState>,
    Path(verifier_id): Path<i64>,
) -> Result<Json<Vec<Attachment>>, AppError> {
    let repo = AttachmentRepository::new(&*state.pool);
    Ok(Json(repo.list_by_verifier(verifier_id).await?))
}

async fn upload_attachment(
    State(state): State<AppState>,
    Path(verifier_id): Path<i64>,
    mut multipart: Multipart,
) -> Result<Json<Attachment>, AppError> {
    // Ensure verifier exists
    VerifierRepository::new(&*state.pool)
        .get_by_id(verifier_id)
        .await?;

    let mut filename = None;
    let mut content_type = None;
    let mut bytes = Vec::new();

    while let Some(field) = multipart.next_field().await? {
        if field.name() == Some("file") {
            filename = field.file_name().map(|s| s.to_string());
            content_type = field.content_type().map(|s| s.to_string());
            bytes = field.bytes().await?.to_vec();
            break;
        }
    }

    if bytes.is_empty() {
        return Err(anyhow::anyhow!("Ingen fil vald").into());
    }

    let orig_name = filename.unwrap_or_else(|| "bilaga.bin".to_string());
    let safe_ext = std::path::Path::new(&orig_name)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("bin");
    let stored_name = format!("{}_{}.{}", verifier_id, uuid::Uuid::new_v4(), safe_ext);

    let att_dir = state.data_dir.join("attachments");
    tokio::fs::create_dir_all(&att_dir).await?;
    let full_path = att_dir.join(&stored_name);
    tokio::fs::write(&full_path, &bytes).await?;

    let repo = AttachmentRepository::new(&*state.pool);
    let created = repo
        .create(NewAttachment {
            verifier_id,
            filename: orig_name,
            content_type: content_type.unwrap_or_else(|| "application/octet-stream".to_string()),
            storage_path: stored_name,
            size_bytes: bytes.len() as i64,
        })
        .await?;

    Ok(Json(created))
}

async fn serve_attachment(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let repo = AttachmentRepository::new(&*state.pool);
    let att = repo.get_by_id(id).await?;
    let full_path = state.data_dir.join("attachments").join(&att.storage_path);
    let bytes = tokio::fs::read(&full_path).await?;

    let mut resp = bytes.into_response();
    if let Ok(ct) = HeaderValue::from_str(&att.content_type) {
        resp.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    if let Ok(cd) = HeaderValue::from_str(&format!(
        "inline; filename=\"{}\"",
        att.filename.replace('"', "")
    )) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok(resp)
}

async fn delete_attachment(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let repo = AttachmentRepository::new(&*state.pool);
    let removed = repo.delete(id).await?;
    let full_path = state.data_dir.join("attachments").join(&removed.storage_path);
    let _ = tokio::fs::remove_file(full_path).await;
    Ok(StatusCode::NO_CONTENT)
}

// ===== Accounts =====

async fn create_account(
    State(state): State<AppState>,
    Json(account): Json<NewAccount>,
) -> Result<Json<Account>, AppError> {
    Ok(Json(AccountRepository::new(&*state.pool).create(account).await?))
}

async fn get_account(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Account>, AppError> {
    Ok(Json(AccountRepository::new(&*state.pool).get_by_id(id).await?))
}

async fn get_account_by_number(
    State(state): State<AppState>,
    Path(number): Path<i32>,
) -> Result<Json<Account>, AppError> {
    Ok(Json(
        AccountRepository::new(&*state.pool)
            .get_by_number(number)
            .await?,
    ))
}

#[derive(Deserialize)]
struct AccountListQuery {
    include_inactive: Option<bool>,
}

async fn list_accounts(
    State(state): State<AppState>,
    Query(q): Query<AccountListQuery>,
) -> Result<Json<Vec<Account>>, AppError> {
    let active_only = !q.include_inactive.unwrap_or(false);
    Ok(Json(
        AccountRepository::new(&*state.pool)
            .list(None, active_only)
            .await?,
    ))
}

#[derive(Deserialize)]
struct FiscalYearQuery {
    fiscal_year_id: Option<i64>,
}

async fn get_account_balances(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Json<HashMap<i64, f64>>, AppError> {
    let map = ReportRepository::new(&*state.pool)
        .account_balances(q.fiscal_year_id)
        .await?;
    Ok(Json(map))
}

#[derive(Deserialize)]
struct SearchQuery {
    query: String,
}

async fn search_accounts(
    State(state): State<AppState>,
    Query(search): Query<SearchQuery>,
) -> Result<Json<Vec<Account>>, AppError> {
    Ok(Json(
        AccountRepository::new(&*state.pool)
            .search(&search.query)
            .await?,
    ))
}

async fn update_account(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(update): Json<UpdateAccount>,
) -> Result<Json<Account>, AppError> {
    Ok(Json(
        AccountRepository::new(&*state.pool)
            .update(id, update)
            .await?,
    ))
}

async fn delete_account(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    AccountRepository::new(&*state.pool).delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ===== Transactions =====

async fn create_transaction(
    State(state): State<AppState>,
    Json(transaction): Json<NewTransaction>,
) -> Result<Json<Transaction>, AppError> {
    Ok(Json(
        TransactionRepository::new(&*state.pool)
            .create(transaction)
            .await?,
    ))
}

async fn get_transaction(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Transaction>, AppError> {
    Ok(Json(
        TransactionRepository::new(&*state.pool)
            .get_by_id(id)
            .await?,
    ))
}

async fn list_transactions_by_verifier(
    State(state): State<AppState>,
    Path(verifier_id): Path<i64>,
) -> Result<Json<Vec<Transaction>>, AppError> {
    Ok(Json(
        TransactionRepository::new(&*state.pool)
            .list_by_verifier(verifier_id)
            .await?,
    ))
}

async fn list_transactions_by_account(
    State(state): State<AppState>,
    Path(account_id): Path<i64>,
) -> Result<Json<Vec<Transaction>>, AppError> {
    Ok(Json(
        TransactionRepository::new(&*state.pool)
            .list_by_account(account_id)
            .await?,
    ))
}

#[derive(Serialize)]
struct BalanceResponse {
    balanced: bool,
    sum: String,
}

async fn validate_verifier_balanced(
    State(state): State<AppState>,
    Path(verifier_id): Path<i64>,
) -> Result<Json<BalanceResponse>, AppError> {
    let repo = TransactionRepository::new(&*state.pool);
    let ore = repo.get_verifier_balance_ore(verifier_id).await?;
    Ok(Json(BalanceResponse {
        balanced: ore == 0,
        sum: bookkeeping_core::format_ore_to_sek(ore),
    }))
}

async fn get_verifier_balance(
    State(state): State<AppState>,
    Path(verifier_id): Path<i64>,
) -> Result<Json<String>, AppError> {
    let ore = TransactionRepository::new(&*state.pool)
        .get_verifier_balance_ore(verifier_id)
        .await?;
    Ok(Json(bookkeeping_core::format_ore_to_sek(ore)))
}

async fn update_transaction(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(update): Json<UpdateTransaction>,
) -> Result<Json<Transaction>, AppError> {
    Ok(Json(
        TransactionRepository::new(&*state.pool)
            .update(id, update)
            .await?,
    ))
}

async fn delete_transaction(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    TransactionRepository::new(&*state.pool).delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ===== Fiscal Years & Opening Balances =====

async fn create_fiscal_year(
    State(state): State<AppState>,
    Json(fiscal_year): Json<NewFiscalYear>,
) -> Result<Json<FiscalYear>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .create(fiscal_year)
            .await?,
    ))
}

async fn get_fiscal_year(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<FiscalYear>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool).get_by_id(id).await?,
    ))
}

async fn get_active_fiscal_year(
    State(state): State<AppState>,
) -> Result<Json<Option<FiscalYear>>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool).get_active().await?,
    ))
}

#[derive(Deserialize)]
struct DateQuery {
    date: String,
}

async fn find_fiscal_year_by_date(
    State(state): State<AppState>,
    Query(query): Query<DateQuery>,
) -> Result<Json<Option<FiscalYear>>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .find_by_date(&query.date)
            .await?,
    ))
}

async fn list_fiscal_years(
    State(state): State<AppState>,
) -> Result<Json<Vec<FiscalYear>>, AppError> {
    Ok(Json(FiscalYearRepository::new(&*state.pool).list().await?))
}

async fn set_active_fiscal_year(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<FiscalYear>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .set_active(id)
            .await?,
    ))
}

async fn close_fiscal_year(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<FiscalYear>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .update(
                id,
                UpdateFiscalYear {
                    is_closed: Some(true),
                    ..Default::default()
                },
            )
            .await?,
    ))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CarryForwardResponse {
    transferred_accounts: usize,
}

async fn carry_forward_balances(
    State(state): State<AppState>,
    Path((from_id, to_id)): Path<(i64, i64)>,
) -> Result<Json<CarryForwardResponse>, AppError> {
    let transferred_accounts = FiscalYearRepository::new(&*state.pool)
        .carry_forward_balances(from_id, to_id)
        .await?;
    Ok(Json(CarryForwardResponse {
        transferred_accounts,
    }))
}

async fn get_fiscal_year_closing_status(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<FiscalYearClosingStatus>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .closing_status(id)
            .await?,
    ))
}

async fn book_year_end_result(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Verifier>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .book_year_end_result(id)
            .await?,
    ))
}

async fn rollover_new_year_equity(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Verifier>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .rollover_new_year_equity(id)
            .await?,
    ))
}

async fn update_fiscal_year(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(update): Json<UpdateFiscalYear>,
) -> Result<Json<FiscalYear>, AppError> {
    Ok(Json(
        FiscalYearRepository::new(&*state.pool)
            .update(id, update)
            .await?,
    ))
}

async fn delete_fiscal_year(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    FiscalYearRepository::new(&*state.pool).delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_opening_balances(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Json<Vec<OpeningBalanceWithAccount>>, AppError> {
    let Some(fy_id) = q.fiscal_year_id else {
        return Ok(Json(Vec::new()));
    };
    Ok(Json(
        OpeningBalanceRepository::new(&*state.pool)
            .list_by_fiscal_year(fy_id)
            .await?,
    ))
}

async fn upsert_opening_balance(
    State(state): State<AppState>,
    Json(item): Json<UpsertOpeningBalance>,
) -> Result<Json<OpeningBalance>, AppError> {
    Ok(Json(
        OpeningBalanceRepository::new(&*state.pool)
            .upsert(item)
            .await?,
    ))
}

async fn delete_opening_balance(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    OpeningBalanceRepository::new(&*state.pool)
        .delete(id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ===== SIE4 Import & Export =====

async fn import_sie_file(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<SieImportSummary>, AppError> {
    let mut file_content = Vec::new();
    while let Some(field) = multipart.next_field().await? {
        if field.name() == Some("file") {
            file_content = field.bytes().await?.to_vec();
            break;
        }
    }

    if file_content.is_empty() {
        return Err(anyhow::anyhow!("Ingen SIE-fil uppladdad").into());
    }

    let summary = import_sie4_into_db(&state.pool, &file_content).await?;
    Ok(Json(summary))
}

async fn export_sie_file(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Response, AppError> {
    let (filename, bytes) = export_sie4_from_db(&state.pool, q.fiscal_year_id).await?;
    let mut resp = bytes.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=ibm437"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok(resp)
}

// ===== Reports =====

#[derive(Deserialize)]
struct ReportQuery {
    fiscal_year_id: Option<i64>,
    from_date: Option<String>,
    to_date: Option<String>,
}

async fn get_balance_sheet(
    State(state): State<AppState>,
    Query(q): Query<ReportQuery>,
) -> Result<Json<BalanceSheet>, AppError> {
    let report = ReportRepository::new(&*state.pool)
        .balance_sheet(q.fiscal_year_id, q.to_date.as_deref())
        .await?;
    Ok(Json(report))
}

async fn get_income_statement(
    State(state): State<AppState>,
    Query(q): Query<ReportQuery>,
) -> Result<Json<IncomeStatement>, AppError> {
    let report = ReportRepository::new(&*state.pool)
        .income_statement(
            q.fiscal_year_id,
            q.from_date.as_deref(),
            q.to_date.as_deref(),
        )
        .await?;
    Ok(Json(report))
}

async fn get_monthly_overview(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Json<Vec<MonthlyPoint>>, AppError> {
    let points = ReportRepository::new(&*state.pool)
        .monthly_overview(q.fiscal_year_id)
        .await?;
    Ok(Json(points))
}

async fn get_general_ledger(
    State(state): State<AppState>,
    Path(account_id): Path<i64>,
    Query(q): Query<ReportQuery>,
) -> Result<Json<GeneralLedger>, AppError> {
    let ledger = ReportRepository::new(&*state.pool)
        .general_ledger(
            account_id,
            q.fiscal_year_id,
            q.from_date.as_deref(),
            q.to_date.as_deref(),
        )
        .await?;
    Ok(Json(ledger))
}

async fn get_trial_balance(
    State(state): State<AppState>,
    Query(q): Query<ReportQuery>,
) -> Result<Json<TrialBalance>, AppError> {
    let tb = ReportRepository::new(&*state.pool)
        .trial_balance(
            q.fiscal_year_id,
            q.from_date.as_deref(),
            q.to_date.as_deref(),
        )
        .await?;
    Ok(Json(tb))
}

async fn get_vat_report(
    State(state): State<AppState>,
    Query(q): Query<ReportQuery>,
) -> Result<Json<VatReport>, AppError> {
    let report = ReportRepository::new(&*state.pool)
        .vat_report(
            q.fiscal_year_id,
            q.from_date.as_deref(),
            q.to_date.as_deref(),
        )
        .await?;
    Ok(Json(report))
}

async fn export_vat_eskd(
    State(state): State<AppState>,
    Query(q): Query<ReportQuery>,
) -> Result<Response, AppError> {
    let (filename, xml) = ReportRepository::new(&*state.pool)
        .generate_vat_eskd_xml(
            q.fiscal_year_id,
            q.from_date.as_deref(),
            q.to_date.as_deref(),
        )
        .await?;
    let mut resp = xml.into_bytes().into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/xml; charset=iso-8859-1"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok(resp)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BookVatSettlementPayload {
    fiscal_year_id: i64,
    from_date: Option<String>,
    to_date: Option<String>,
    booking_date: String,
}

async fn book_vat_settlement(
    State(state): State<AppState>,
    Json(payload): Json<BookVatSettlementPayload>,
) -> Result<Json<Verifier>, AppError> {
    let ver = ReportRepository::new(&*state.pool)
        .book_vat_settlement(
            payload.fiscal_year_id,
            payload.from_date.as_deref(),
            payload.to_date.as_deref(),
            &payload.booking_date,
        )
        .await?;
    Ok(Json(ver))
}

async fn export_ne_sru_info(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Response, AppError> {
    let (_, info_bytes, _) = ReportRepository::new(&*state.pool)
        .generate_ne_sru_files(q.fiscal_year_id)
        .await?;
    let mut resp = info_bytes.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=iso-8859-1"),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"INFO.SRU\""),
    );
    Ok(resp)
}

async fn export_ne_sru_blanketter(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Response, AppError> {
    let (_, _, blanketter_bytes) = ReportRepository::new(&*state.pool)
        .generate_ne_sru_files(q.fiscal_year_id)
        .await?;
    let mut resp = blanketter_bytes.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=iso-8859-1"),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"BLANKETTER.SRU\""),
    );
    Ok(resp)
}

// ===== Bank CSV Reconciliation =====

async fn bank_overview(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Json<BankOverview>, AppError> {
    Ok(Json(
        BankRepository::new(&*state.pool)
            .overview(q.fiscal_year_id)
            .await?,
    ))
}

async fn bank_import_csv(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<BankImportSummary>, AppError> {
    let mut bytes = Vec::new();
    while let Some(field) = multipart.next_field().await? {
        if field.name() == Some("file") {
            bytes = field.bytes().await?.to_vec();
            break;
        }
    }
    if bytes.is_empty() {
        return Err(anyhow::anyhow!("Ingen CSV-fil uppladdad").into());
    }
    Ok(Json(
        BankRepository::new(&*state.pool).import_csv(&bytes).await?,
    ))
}

async fn bank_link_verifier(
    State(state): State<AppState>,
    Path((bank_tx_id, verifier_id)): Path<(i64, i64)>,
) -> Result<StatusCode, AppError> {
    BankRepository::new(&*state.pool)
        .link_verifier(bank_tx_id, verifier_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct IgnoreBankPayload {
    ignored: bool,
}

async fn bank_set_ignored(
    State(state): State<AppState>,
    Path(bank_tx_id): Path<i64>,
    Json(payload): Json<IgnoreBankPayload>,
) -> Result<StatusCode, AppError> {
    BankRepository::new(&*state.pool)
        .set_ignored(bank_tx_id, payload.ignored)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn bank_clear_all(State(state): State<AppState>) -> Result<StatusCode, AppError> {
    BankRepository::new(&*state.pool).clear_all().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_bank_rules(State(state): State<AppState>) -> Result<Json<Vec<BankRule>>, AppError> {
    Ok(Json(BankRepository::new(&*state.pool).list_rules().await?))
}

async fn create_bank_rule(
    State(state): State<AppState>,
    Json(payload): Json<UpsertBankRule>,
) -> Result<Json<BankRule>, AppError> {
    Ok(Json(
        BankRepository::new(&*state.pool)
            .create_rule(payload)
            .await?,
    ))
}

async fn update_bank_rule(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpsertBankRule>,
) -> Result<Json<BankRule>, AppError> {
    Ok(Json(
        BankRepository::new(&*state.pool)
            .update_rule(id, payload)
            .await?,
    ))
}

async fn delete_bank_rule(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    BankRepository::new(&*state.pool).delete_rule(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuickBookBankPayload {
    template_id: i64,
    description_override: Option<String>,
    fiscal_year_id: Option<i64>,
}

async fn bank_quick_book(
    State(state): State<AppState>,
    Path(bank_tx_id): Path<i64>,
    Json(payload): Json<QuickBookBankPayload>,
) -> Result<Json<Verifier>, AppError> {
    let ver = BankRepository::new(&*state.pool)
        .quick_book(
            bank_tx_id,
            payload.template_id,
            payload.description_override.as_deref(),
            payload.fiscal_year_id,
        )
        .await?;
    Ok(Json(ver))
}

// ===== Mileage Log (Körjournal) =====

async fn list_mileage(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Json<Vec<MileageTrip>>, AppError> {
    Ok(Json(
        MileageRepository::new(&*state.pool)
            .list(q.fiscal_year_id)
            .await?,
    ))
}

async fn create_mileage(
    State(state): State<AppState>,
    Json(payload): Json<NewMileageTrip>,
) -> Result<Json<MileageTrip>, AppError> {
    Ok(Json(
        MileageRepository::new(&*state.pool).create(payload).await?,
    ))
}

async fn delete_mileage(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    MileageRepository::new(&*state.pool).delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BookMileagePayload {
    fiscal_year_id: i64,
    booking_date: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BookMileageResponse {
    verifier_id: i64,
    booked_trips: usize,
    total_amount: f64,
}

async fn book_mileage(
    State(state): State<AppState>,
    Json(payload): Json<BookMileagePayload>,
) -> Result<Json<BookMileageResponse>, AppError> {
    let (verifier_id, booked_trips, total_amount) = MileageRepository::new(&*state.pool)
        .book_unbooked(payload.fiscal_year_id, &payload.booking_date)
        .await?;
    Ok(Json(BookMileageResponse {
        verifier_id,
        booked_trips,
        total_amount,
    }))
}

async fn get_ne_bilaga(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Json<NeBilagaReport>, AppError> {
    let report = ReportRepository::new(&*state.pool)
        .ne_bilaga_summary(q.fiscal_year_id)
        .await?;
    Ok(Json(report))
}

// ===== Paperless-ngx Proxy =====

async fn paperless_status(
    State(state): State<AppState>,
) -> Result<Json<PaperlessStatusResponse>, AppError> {
    let cfg = resolve_paperless_config(&state.pool).await?;
    Ok(Json(fetch_status(&state.http_client, &cfg).await))
}

#[derive(Deserialize)]
struct PaperlessDocsQuery {
    query: Option<String>,
    tag: Option<String>,
    unbooked_only: Option<bool>,
    page: Option<u32>,
}

async fn paperless_documents(
    State(state): State<AppState>,
    Query(q): Query<PaperlessDocsQuery>,
) -> Result<Json<PaperlessDocumentsResponse>, AppError> {
    let cfg = resolve_paperless_config(&state.pool).await?;
    let docs = fetch_documents(
        &state.http_client,
        &state.pool,
        &cfg,
        q.query.as_deref(),
        q.tag.as_deref(),
        q.unbooked_only.unwrap_or(false),
        q.page.unwrap_or(1),
    )
    .await?;
    Ok(Json(docs))
}

async fn paperless_thumb(
    State(state): State<AppState>,
    Path(doc_id): Path<i64>,
) -> Result<Response, AppError> {
    let cfg = resolve_paperless_config(&state.pool).await?;
    let (content_type, bytes) =
        proxy_document_binary(&state.http_client, &cfg, doc_id, "thumb").await?;
    let mut resp = bytes.into_response();
    if let Ok(ct) = HeaderValue::from_str(&content_type) {
        resp.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok(resp)
}

async fn paperless_preview(
    State(state): State<AppState>,
    Path(doc_id): Path<i64>,
) -> Result<Response, AppError> {
    let cfg = resolve_paperless_config(&state.pool).await?;
    let (content_type, bytes) =
        proxy_document_binary(&state.http_client, &cfg, doc_id, "preview").await?;
    let mut resp = bytes.into_response();
    if let Ok(ct) = HeaderValue::from_str(&content_type) {
        resp.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    Ok(resp)
}

async fn paperless_mark_booked(
    State(state): State<AppState>,
    Path(doc_id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let cfg = resolve_paperless_config(&state.pool).await?;
    mark_document_booked(&state.http_client, &cfg, doc_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn paperless_suggest(
    State(state): State<AppState>,
    Path(doc_id): Path<i64>,
) -> Result<Json<AutofillSuggestion>, AppError> {
    let cfg = resolve_paperless_config(&state.pool).await?;
    let doc = fetch_single_document(&state.http_client, &cfg, doc_id).await?;
    let suggestion = suggest_verifier_from_paperless(&state.pool, &doc).await?;
    Ok(Json(suggestion))
}

// ===== Verifier Templates (Bokföringsmallar) =====

async fn list_templates(
    State(state): State<AppState>,
) -> Result<Json<Vec<VerifierTemplate>>, AppError> {
    Ok(Json(TemplateRepository::new(&*state.pool).list().await?))
}

async fn create_template(
    State(state): State<AppState>,
    Json(payload): Json<UpsertVerifierTemplate>,
) -> Result<Json<VerifierTemplate>, AppError> {
    Ok(Json(
        TemplateRepository::new(&*state.pool).create(payload).await?,
    ))
}

async fn update_template(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpsertVerifierTemplate>,
) -> Result<Json<VerifierTemplate>, AppError> {
    Ok(Json(
        TemplateRepository::new(&*state.pool)
            .update(id, payload)
            .await?,
    ))
}

async fn delete_template(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    TemplateRepository::new(&*state.pool).delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ApplyTemplateRequest {
    amount: String,
}

async fn apply_template(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(req): Json<ApplyTemplateRequest>,
) -> Result<Json<Vec<NewVerifierLine>>, AppError> {
    let repo = TemplateRepository::new(&*state.pool);
    let tpl = repo.get_by_id(id).await?;
    let _ = repo.increment_usage(id).await;
    let lines = repo.apply_template(&tpl, &req.amount).await?;
    Ok(Json(lines))
}

async fn create_template_from_verifier(
    State(state): State<AppState>,
    Path(verifier_id): Path<i64>,
    Json(payload): Json<CreateTemplateFromVerifierPayload>,
) -> Result<Json<VerifierTemplate>, AppError> {
    let created = TemplateRepository::new(&*state.pool)
        .create_from_verifier(verifier_id, payload)
        .await?;
    Ok(Json(created))
}

// ===== Customers & Invoices (Kundregister & Fakturering) =====

async fn list_customers(State(state): State<AppState>) -> Result<Json<Vec<Customer>>, AppError> {
    Ok(Json(CustomerRepository::new(&*state.pool).list().await?))
}

async fn create_customer(
    State(state): State<AppState>,
    Json(payload): Json<NewCustomer>,
) -> Result<Json<Customer>, AppError> {
    Ok(Json(
        CustomerRepository::new(&*state.pool).create(payload).await?,
    ))
}

async fn update_customer(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateCustomer>,
) -> Result<Json<Customer>, AppError> {
    Ok(Json(
        CustomerRepository::new(&*state.pool)
            .update(id, payload)
            .await?,
    ))
}

async fn delete_customer(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    CustomerRepository::new(&*state.pool).delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_invoices(
    State(state): State<AppState>,
    Query(q): Query<FiscalYearQuery>,
) -> Result<Json<Vec<Invoice>>, AppError> {
    Ok(Json(
        InvoiceRepository::new(&*state.pool)
            .list(q.fiscal_year_id)
            .await?,
    ))
}

async fn next_invoice_number(State(state): State<AppState>) -> Result<Json<i32>, AppError> {
    Ok(Json(
        InvoiceRepository::new(&*state.pool)
            .next_invoice_number()
            .await?,
    ))
}

async fn get_invoice(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Invoice>, AppError> {
    Ok(Json(
        InvoiceRepository::new(&*state.pool).get_by_id(id).await?,
    ))
}

async fn create_invoice(
    State(state): State<AppState>,
    Json(payload): Json<CreateInvoicePayload>,
) -> Result<Json<Invoice>, AppError> {
    Ok(Json(
        InvoiceRepository::new(&*state.pool).create(payload).await?,
    ))
}

async fn mark_invoice_sent(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Invoice>, AppError> {
    Ok(Json(
        InvoiceRepository::new(&*state.pool).mark_sent(id).await?,
    ))
}

async fn mark_invoice_paid(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<MarkInvoicePaidPayload>,
) -> Result<Json<Invoice>, AppError> {
    Ok(Json(
        InvoiceRepository::new(&*state.pool)
            .mark_paid(id, payload)
            .await?,
    ))
}

async fn cancel_invoice(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Invoice>, AppError> {
    Ok(Json(
        InvoiceRepository::new(&*state.pool).cancel(id).await?,
    ))
}

async fn delete_invoice(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    InvoiceRepository::new(&*state.pool).delete_draft(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ===== Full Backup (.tar.gz: consistent SQLite snapshot + attachments/) =====

async fn download_backup(State(state): State<AppState>) -> Result<Response, AppError> {
    let abs_data_dir = tokio::fs::canonicalize(&state.data_dir).await?;
    let job_id = uuid::Uuid::new_v4();
    let stage_dir = abs_data_dir.join("tmp").join(format!("backup_{}", job_id));
    tokio::fs::create_dir_all(&stage_dir).await?;

    let snap_db = stage_dir.join("bokforing.db");
    let snap_str = snap_db.to_string_lossy().to_string();
    sqlx::query("VACUUM INTO ?")
        .bind(&snap_str)
        .execute(&*state.pool)
        .await?;

    let archive_path = abs_data_dir.join("tmp").join(format!("backup_{}.tar.gz", job_id));
    let mut cmd = tokio::process::Command::new("tar");
    cmd.arg("-czf")
        .arg(&archive_path)
        .arg("-C")
        .arg(&stage_dir)
        .arg("bokforing.db");

    let att_dir = abs_data_dir.join("attachments");
    if att_dir.exists() {
        cmd.arg("-C").arg(&abs_data_dir).arg("attachments");
    }

    let status = cmd.status().await?;
    let _ = tokio::fs::remove_dir_all(&stage_dir).await;

    if !status.success() {
        let _ = tokio::fs::remove_file(&archive_path).await;
        return Err(anyhow::anyhow!("Kunde inte skapa säkerhetskopia (tar-fel)").into());
    }

    let bytes = tokio::fs::read(&archive_path).await?;
    let _ = tokio::fs::remove_file(&archive_path).await;

    let filename = format!(
        "konthr_backup_{}.tar.gz",
        Utc::now().format("%Y%m%d_%H%M")
    );
    let mut resp = bytes.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/gzip"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok(resp)
}

async fn download_db_backup(State(state): State<AppState>) -> Result<Response, AppError> {
    let tmp_dir = state.data_dir.join("tmp");
    tokio::fs::create_dir_all(&tmp_dir).await?;
    let snap_path = tmp_dir.join(format!("backup_{}.db", uuid::Uuid::new_v4()));
    let snap_str = snap_path.to_string_lossy().to_string();

    sqlx::query("VACUUM INTO ?")
        .bind(&snap_str)
        .execute(&*state.pool)
        .await?;

    let bytes = tokio::fs::read(&snap_path).await?;
    let _ = tokio::fs::remove_file(&snap_path).await;

    let filename = format!("konthr_db_{}.db", Utc::now().format("%Y%m%d_%H%M"));
    let mut resp = bytes.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok(resp)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupRestoreSummary {
    fiscal_years: i64,
    verifiers: i64,
    attachments_restored: usize,
}

fn count_files_recursive(dir: &std::path::Path) -> usize {
    let mut count = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                count += count_files_recursive(&p);
            } else {
                count += 1;
            }
        }
    }
    count
}

async fn restore_backup(
    State(shared): State<SharedState>,
    mut multipart: Multipart,
) -> Result<Json<BackupRestoreSummary>, AppError> {
    let _guard = shared.restore_lock.lock().await;

    let abs_data_dir = tokio::fs::canonicalize(&shared.data_dir).await?;
    let job_id = uuid::Uuid::new_v4();
    let tmp_root = abs_data_dir.join("tmp");
    tokio::fs::create_dir_all(&tmp_root).await?;

    let upload_path = tmp_root.join(format!("restore_upload_{}", job_id));
    let stage_dir = tmp_root.join(format!("restore_stage_{}", job_id));

    let mut orig_filename = String::new();
    let mut uploaded_bytes: u64 = 0;

    while let Some(mut field) = multipart.next_field().await? {
        if field.name() == Some("file") {
            orig_filename = field.file_name().unwrap_or("backup.tar.gz").to_string();
            let mut out = tokio::fs::File::create(&upload_path).await?;
            while let Some(chunk) = field.chunk().await? {
                uploaded_bytes += chunk.len() as u64;
                out.write_all(&chunk).await?;
            }
            out.flush().await?;
            break;
        }
    }

    if uploaded_bytes == 0 {
        let _ = tokio::fs::remove_file(&upload_path).await;
        return Err(anyhow::anyhow!("Ingen backup-fil uppladdad").into());
    }

    // Detect raw SQLite .db vs .tar.gz archive
    let mut magic = [0u8; 16];
    let is_raw_sqlite = if let Ok(mut f) = std::fs::File::open(&upload_path) {
        use std::io::Read;
        f.read_exact(&mut magic).is_ok() && &magic == b"SQLite format 3\0"
    } else {
        false
    };

    tokio::fs::create_dir_all(&stage_dir).await?;
    let mut staged_db = stage_dir.join("bokforing.db");
    let mut staged_attachments: Option<PathBuf> = None;

    if is_raw_sqlite || orig_filename.to_lowercase().ends_with(".db") {
        tokio::fs::copy(&upload_path, &staged_db).await?;
    } else {
        // Validate archive entries against path traversal before extracting
        let list_out = tokio::process::Command::new("tar")
            .arg("-tzf")
            .arg(&upload_path)
            .output()
            .await?;
        if !list_out.status.success() {
            let _ = tokio::fs::remove_file(&upload_path).await;
            let _ = tokio::fs::remove_dir_all(&stage_dir).await;
            return Err(anyhow::anyhow!(
                "Ogiltigt arkivformat — förväntade en .tar.gz-backup från KonTHR eller en .db-fil"
            )
            .into());
        }
        let listing = String::from_utf8_lossy(&list_out.stdout);
        for line in listing.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('/') || trimmed.split('/').any(|seg| seg == "..") {
                let _ = tokio::fs::remove_file(&upload_path).await;
                let _ = tokio::fs::remove_dir_all(&stage_dir).await;
                return Err(anyhow::anyhow!("Ogiltig sökväg i backup-arkivet").into());
            }
        }

        let extract_status = tokio::process::Command::new("tar")
            .arg("--no-same-owner")
            .arg("--no-same-permissions")
            .arg("-xzf")
            .arg(&upload_path)
            .arg("-C")
            .arg(&stage_dir)
            .status()
            .await?;

        if !extract_status.success() {
            let _ = tokio::fs::remove_file(&upload_path).await;
            let _ = tokio::fs::remove_dir_all(&stage_dir).await;
            return Err(anyhow::anyhow!("Kunde inte packa upp backup-arkivet").into());
        }

        // Locate bokforing.db (either at root or one folder deep)
        if !staged_db.exists() {
            let mut found = None;
            if let Ok(entries) = std::fs::read_dir(&stage_dir) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("bokforing.db");
                    if candidate.exists() {
                        found = Some(candidate);
                        let att = entry.path().join("attachments");
                        if att.is_dir() {
                            staged_attachments = Some(att);
                        }
                        break;
                    }
                }
            }
            if let Some(f) = found {
                staged_db = f;
            } else {
                let _ = tokio::fs::remove_file(&upload_path).await;
                let _ = tokio::fs::remove_dir_all(&stage_dir).await;
                return Err(anyhow::anyhow!("Hittade ingen bokforing.db i backup-arkivet").into());
            }
        } else {
            let att = stage_dir.join("attachments");
            if att.is_dir() {
                staged_attachments = Some(att);
            }
        }
    }

    let _ = tokio::fs::remove_file(&upload_path).await;

    // Validate & auto-migrate staged database BEFORE touching live data
    let staged_url = format!("sqlite:{}", staged_db.to_string_lossy());
    let check_pool = match initialize_database(&staged_url).await {
        Ok(p) => p,
        Err(e) => {
            let _ = tokio::fs::remove_dir_all(&stage_dir).await;
            return Err(anyhow::anyhow!("Backup-databasen kunde inte verifieras: {}", e).into());
        }
    };

    let (fiscal_years,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM fiscal_years")
        .fetch_one(&check_pool)
        .await
        .unwrap_or((0,));
    let (verifiers,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM verifiers")
        .fetch_one(&check_pool)
        .await
        .unwrap_or((0,));

    // Checkpoint WAL on staged DB so all migrated data lives in the single bokforing.db file
    let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
        .execute(&check_pool)
        .await;
    check_pool.close().await;

    // Keep a safety pre-restore snapshot of the previous DB on disk
    let live_db = &shared.db_file_path;
    if live_db.exists() {
        let safety_copy = tmp_root.join(format!(
            "pre_restore_{}.db",
            Utc::now().format("%Y%m%d_%H%M%S")
        ));
        let _ = tokio::fs::copy(live_db, &safety_copy).await;
    }

    // Close existing SQLite pool cleanly so no connections hold old inode
    let old_pool = shared.pool_slot.read().unwrap().clone();
    old_pool.close().await;

    // Remove WAL/SHM sidecar files before swapping live DB
    let wal_path = PathBuf::from(format!("{}-wal", live_db.to_string_lossy()));
    let shm_path = PathBuf::from(format!("{}-shm", live_db.to_string_lossy()));
    let _ = tokio::fs::remove_file(&wal_path).await;
    let _ = tokio::fs::remove_file(&shm_path).await;

    if let Some(parent) = live_db.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::copy(&staged_db, live_db).await?;

    // Swap attachments directory if present in backup
    let mut attachments_restored = 0usize;
    if let Some(ref src_att) = staged_attachments {
        attachments_restored = count_files_recursive(src_att);
        let live_att = abs_data_dir.join("attachments");
        let prev_att = tmp_root.join(format!("attachments_prev_{}", job_id));
        if live_att.exists() {
            let _ = tokio::fs::rename(&live_att, &prev_att).await;
        }
        if tokio::fs::rename(src_att, &live_att).await.is_err() {
            tokio::fs::create_dir_all(&live_att).await?;
            let _ = tokio::process::Command::new("cp")
                .arg("-a")
                .arg(format!("{}/.", src_att.to_string_lossy()))
                .arg(&live_att)
                .status()
                .await;
        }
        let _ = tokio::fs::remove_dir_all(&prev_att).await;
    }

    let _ = tokio::fs::remove_dir_all(&stage_dir).await;

    // Open fresh SQLite pool against the restored DB and hot-swap it into SharedState
    let new_pool = initialize_database(&shared.database_url).await?;
    {
        let mut slot = shared.pool_slot.write().unwrap();
        *slot = new_pool;
    }

    info!(
        "Backup restored successfully: {} fiscal years, {} verifiers, {} attachment files",
        fiscal_years, verifiers, attachments_restored
    );

    Ok(Json(BackupRestoreSummary {
        fiscal_years,
        verifiers,
        attachments_restored,
    }))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "web_server=info,tower_http=info".into()),
        )
        .init();

    let data_dir = PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "data".to_string()));
    tokio::fs::create_dir_all(&data_dir).await?;

    let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        format!("sqlite:{}", data_dir.join("bokforing.db").to_string_lossy())
    });
    info!("Connecting to database: {}", db_url);

    let pool = initialize_database(&db_url).await?;
    info!("Database initialized and migrations applied");

    // Ensure at least one fiscal year exists on fresh install
    let fy_repo = FiscalYearRepository::new(&pool);
    if fy_repo.list().await?.is_empty() {
        let year = Utc::now().format("%Y").to_string();
        let _ = fy_repo
            .create(NewFiscalYear {
                start_date: format!("{}-01-01", year),
                end_date: format!("{}-12-31", year),
                description: format!("Räkenskapsår {}", year),
                is_active: true,
            })
            .await;
        info!("Created initial fiscal year {}", year);
    }

    let auth = AuthConfig::from_env();
    if auth.is_enabled() {
        info!("Password authentication enabled via APP_PASSWORD");
    } else {
        info!("Running without built-in password auth (set APP_PASSWORD to enable)");
    }

    let db_file_path = db_url
        .strip_prefix("sqlite:")
        .map(|s| s.split('?').next().unwrap_or(s))
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("bokforing.db"));

    let shared = SharedState {
        pool_slot: Arc::new(RwLock::new(pool)),
        restore_lock: Arc::new(tokio::sync::Mutex::new(())),
        database_url: db_url,
        db_file_path,
        http_client: build_http_client(),
        data_dir,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let auth_router = Router::new()
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .with_state(auth.clone());

    let api_router = Router::new()
        .route("/api/health", get(health))
        .route("/api/initialize", post(initialize_db))
        // Settings
        .route("/api/settings", get(get_settings))
        .route("/api/settings", put(update_settings))
        // Verifiers
        .route("/api/verifiers", get(list_verifiers))
        .route("/api/verifiers", post(create_verifier))
        .route("/api/verifiers/full", post(create_verifier_full))
        .route("/api/verifiers/next-number", get(get_next_verifier_number))
        .route("/api/verifiers/:id", get(get_verifier))
        .route("/api/verifiers/:id", put(update_verifier))
        .route("/api/verifiers/:id", delete(delete_verifier))
        .route("/api/verifiers/:id/reverse", post(reverse_verifier))
        // Attachments
        .route("/api/verifiers/:id/attachments", get(list_attachments))
        .route("/api/verifiers/:id/attachments", post(upload_attachment))
        .route("/api/attachments/:id/file", get(serve_attachment))
        .route("/api/attachments/:id", delete(delete_attachment))
        // Accounts
        .route("/api/accounts", get(list_accounts))
        .route("/api/accounts", post(create_account))
        .route("/api/accounts/balances", get(get_account_balances))
        .route("/api/accounts/search", get(search_accounts))
        .route("/api/accounts/:id", get(get_account))
        .route("/api/accounts/:id", put(update_account))
        .route("/api/accounts/:id", delete(delete_account))
        .route("/api/accounts/by-number/:number", get(get_account_by_number))
        // Transactions
        .route("/api/transactions", post(create_transaction))
        .route("/api/transactions/:id", get(get_transaction))
        .route("/api/transactions/:id", put(update_transaction))
        .route("/api/transactions/:id", delete(delete_transaction))
        .route(
            "/api/transactions/verifier/:verifier_id",
            get(list_transactions_by_verifier),
        )
        .route(
            "/api/transactions/account/:account_id",
            get(list_transactions_by_account),
        )
        .route(
            "/api/transactions/verifier/:verifier_id/balance",
            get(validate_verifier_balanced),
        )
        .route(
            "/api/transactions/verifier/:verifier_id/sum",
            get(get_verifier_balance),
        )
        // Fiscal Years & Opening Balances
        .route("/api/fiscal-years", get(list_fiscal_years))
        .route("/api/fiscal-years", post(create_fiscal_year))
        .route("/api/fiscal-years/active", get(get_active_fiscal_year))
        .route("/api/fiscal-years/by-date", get(find_fiscal_year_by_date))
        .route("/api/fiscal-years/:id", get(get_fiscal_year))
        .route("/api/fiscal-years/:id", put(update_fiscal_year))
        .route("/api/fiscal-years/:id", delete(delete_fiscal_year))
        .route("/api/fiscal-years/:id/activate", post(set_active_fiscal_year))
        .route("/api/fiscal-years/:id/close", post(close_fiscal_year))
        .route(
            "/api/fiscal-years/:id/closing-status",
            get(get_fiscal_year_closing_status),
        )
        .route(
            "/api/fiscal-years/:id/book-result",
            post(book_year_end_result),
        )
        .route(
            "/api/fiscal-years/:id/rollover-equity",
            post(rollover_new_year_equity),
        )
        .route(
            "/api/fiscal-years/:from_id/carry-forward/:to_id",
            post(carry_forward_balances),
        )
        .route("/api/opening-balances", get(list_opening_balances))
        .route("/api/opening-balances", post(upsert_opening_balance))
        .route("/api/opening-balances/:id", delete(delete_opening_balance))
        // SIE4 Import / Export
        .route("/api/sie/import", post(import_sie_file))
        .route("/api/import/sie", post(import_sie_file))
        .route("/api/sie/export", get(export_sie_file))
        // Reports
        .route("/api/reports/balance-sheet", get(get_balance_sheet))
        .route("/api/reports/income-statement", get(get_income_statement))
        .route("/api/reports/monthly", get(get_monthly_overview))
        .route(
            "/api/reports/general-ledger/:account_id",
            get(get_general_ledger),
        )
        .route("/api/reports/trial-balance", get(get_trial_balance))
        .route("/api/reports/vat", get(get_vat_report))
        .route("/api/reports/vat/eskd", get(export_vat_eskd))
        .route("/api/reports/vat/book-settlement", post(book_vat_settlement))
        .route("/api/reports/ne-bilaga", get(get_ne_bilaga))
        .route("/api/reports/ne-bilaga/sru/info", get(export_ne_sru_info))
        .route(
            "/api/reports/ne-bilaga/sru/blanketter",
            get(export_ne_sru_blanketter),
        )
        // Bank CSV Reconciliation & Smart Bank Rules
        .route("/api/bank/overview", get(bank_overview))
        .route("/api/bank/import", post(bank_import_csv))
        .route("/api/bank/rules", get(list_bank_rules))
        .route("/api/bank/rules", post(create_bank_rule))
        .route("/api/bank/rules/:id", put(update_bank_rule))
        .route("/api/bank/rules/:id", delete(delete_bank_rule))
        .route("/api/bank/:id/quick-book", post(bank_quick_book))
        .route("/api/bank/:id/link/:verifier_id", post(bank_link_verifier))
        .route("/api/bank/:id/ignore", post(bank_set_ignored))
        .route("/api/bank", delete(bank_clear_all))
        // Mileage Log (Körjournal)
        .route("/api/mileage", get(list_mileage))
        .route("/api/mileage", post(create_mileage))
        .route("/api/mileage/:id", delete(delete_mileage))
        .route("/api/mileage/book", post(book_mileage))
        // Paperless-ngx Proxy
        .route("/api/paperless/status", get(paperless_status))
        .route("/api/paperless/documents", get(paperless_documents))
        .route("/api/paperless/documents/:id/thumb", get(paperless_thumb))
        .route("/api/paperless/documents/:id/preview", get(paperless_preview))
        .route(
            "/api/paperless/documents/:id/mark-booked",
            post(paperless_mark_booked),
        )
        .route(
            "/api/paperless/documents/:id/suggest",
            get(paperless_suggest),
        )
        // Verifier Templates
        .route("/api/templates", get(list_templates))
        .route("/api/templates", post(create_template))
        .route("/api/templates/:id", put(update_template))
        .route("/api/templates/:id", delete(delete_template))
        .route("/api/templates/:id/apply", post(apply_template))
        .route(
            "/api/templates/from-verifier/:verifier_id",
            post(create_template_from_verifier),
        )
        // Customers & Invoices
        .route("/api/customers", get(list_customers))
        .route("/api/customers", post(create_customer))
        .route("/api/customers/:id", put(update_customer))
        .route("/api/customers/:id", delete(delete_customer))
        .route("/api/invoices", get(list_invoices))
        .route("/api/invoices", post(create_invoice))
        .route("/api/invoices/next-number", get(next_invoice_number))
        .route("/api/invoices/:id", get(get_invoice))
        .route("/api/invoices/:id", delete(delete_invoice))
        .route("/api/invoices/:id/send", post(mark_invoice_sent))
        .route("/api/invoices/:id/pay", post(mark_invoice_paid))
        .route("/api/invoices/:id/cancel", post(cancel_invoice))
        // Backup
        .route("/api/backup", get(download_backup))
        .route("/api/backup/db", get(download_db_backup))
        .layer(DefaultBodyLimit::max(50 * 1024 * 1024)) // 50 MB for large SIE files / PDFs
        .with_state(shared.clone());

    let restore_router = Router::new()
        .route("/api/backup/restore", post(restore_backup))
        .layer(DefaultBodyLimit::max(512 * 1024 * 1024)) // 512 MB for full backups with PDFs
        .with_state(shared);

    let mut app = Router::new()
        .merge(auth_router)
        .merge(api_router)
        .merge(restore_router)
        .layer(middleware::from_fn_with_state(
            auth,
            require_auth_middleware,
        ))
        .layer(cors);

    // Serve built React SPA if STATIC_DIR exists
    let static_dir =
        std::env::var("STATIC_DIR").unwrap_or_else(|_| "frontend/dist".to_string());
    let static_path = PathBuf::from(&static_dir);
    if static_path.exists() {
        info!("Serving frontend static files from {}", static_dir);
        let index_file = static_path.join("index.html");
        app = app.fallback_service(
            ServeDir::new(&static_path).fallback(ServeFile::new(index_file)),
        );
    } else {
        info!(
            "Static dir '{}' not found; serving API only (run Vite dev server for frontend)",
            static_dir
        );
    }

    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| {
        let port = std::env::var("PORT").unwrap_or_else(|_| "3001".to_string());
        format!("0.0.0.0:{}", port)
    });

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    info!("KonTHR server listening on http://{}", bind_addr);

    axum::serve(listener, app).await?;
    Ok(())
}
