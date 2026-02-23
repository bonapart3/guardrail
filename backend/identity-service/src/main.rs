//! GuardRail Identity Service
//!
//! Manages identities (humans, agents, organizations), their keys, and credentials.

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use guardrail_shared::{
    ApiResponse, CreateIdentityRequest, Credential, CredentialType, GuardRailError, Identity,
    IdentityKey, IdentityType, KeyType, PaginatedResponse, Result, AUTHENTICATED_ORG_ID_HEADER,
    AUTHENTICATED_USER_ID_HEADER, AUTHENTICATED_USER_ROLE_HEADER, SERVICE_SIGNATURE_HEADER,
    SERVICE_TIMESTAMP_HEADER,
};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

mod vc;

// ============================================================================
// Application State
// ============================================================================

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub service_auth_secret: String,
    pub signature_max_skew_secs: i64,
}

// ============================================================================
// Request/Response Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<i32>,
    pub per_page: Option<i32>,
    pub identity_type: Option<String>,
    pub search: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AttachKeyRequest {
    pub key_type: KeyType,
    pub public_key: String,
    pub chain: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AddCredentialRequest {
    pub credential_type: CredentialType,
    pub provider: String,
    pub value: serde_json::Value,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct PolicyAttributesRequest {
    /// Optional Verifiable Presentation for privacy-preserving path (BBS+ selective disclosure).
    pub presentation: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
}

fn header_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

fn service_actor_context_from_headers(headers: &HeaderMap) -> String {
    guardrail_shared::canonicalize_service_actor_context(
        header_value(headers, AUTHENTICATED_USER_ID_HEADER),
        header_value(headers, AUTHENTICATED_USER_ROLE_HEADER),
        header_value(headers, AUTHENTICATED_ORG_ID_HEADER),
    )
}

// ============================================================================
// Handlers
// ============================================================================

async fn health() -> impl IntoResponse {
    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "identity-service".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

async fn live() -> impl IntoResponse {
    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "identity-service".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

async fn internal_service_auth_middleware(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    if path == "/health" || path == "/health/ready" || path == "/health/live" {
        return next.run(request).await;
    }

    let headers = request.headers();

    let timestamp = match headers
        .get(SERVICE_TIMESTAMP_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<i64>().ok())
    {
        Some(ts) => ts,
        None => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<()>::error(
                    "UNAUTHORIZED",
                    "Missing or invalid signature timestamp",
                )),
            )
                .into_response();
        }
    };

    let now = Utc::now().timestamp();
    if (now - timestamp).abs() > state.signature_max_skew_secs {
        tracing::warn!("Rejected internal request with stale signature timestamp");
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiResponse::<()>::error(
                "UNAUTHORIZED",
                "Stale signature timestamp",
            )),
        )
            .into_response();
    }

    let signature = match headers
        .get(SERVICE_SIGNATURE_HEADER)
        .and_then(|v| v.to_str().ok())
    {
        Some(sig) => sig.to_string(),
        None => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<()>::error(
                    "UNAUTHORIZED",
                    "Missing request signature",
                )),
            )
                .into_response();
        }
    };

    let method = request.method().as_str().to_string();
    let query = request.uri().query().map(|q| q.to_string());
    let (parts, body) = request.into_parts();
    let body_bytes = match axum::body::to_bytes(body, 10 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::<()>::error(
                    "INVALID_REQUEST",
                    "Request body too large",
                )),
            )
                .into_response();
        }
    };
    let body_text = String::from_utf8_lossy(&body_bytes);
    let actor_context = service_actor_context_from_headers(&parts.headers);
    if !guardrail_shared::verify_service_request_signature_with_context(
        &state.service_auth_secret,
        &method,
        &path,
        query.as_deref(),
        timestamp,
        &body_text,
        Some(&actor_context),
        &signature,
    ) {
        tracing::warn!("Rejected internal request with invalid service signature");
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiResponse::<()>::error(
                "UNAUTHORIZED",
                "Invalid request signature",
            )),
        )
            .into_response();
    }

    let request = Request::from_parts(parts, Body::from(body_bytes));
    next.run(request).await
}

async fn create_identity(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateIdentityRequest>,
) -> impl IntoResponse {
    match create_identity_impl(&state.db, req).await {
        Ok(identity) => (StatusCode::CREATED, Json(ApiResponse::success(identity))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Identity>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn create_identity_impl(db: &PgPool, req: CreateIdentityRequest) -> Result<Identity> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let metadata = req.metadata.unwrap_or(serde_json::json!({}));

    let identity = sqlx::query_as::<_, Identity>(
        r#"
        INSERT INTO identities (id, identity_type, external_id, display_name, metadata, organization_id, is_active, created_at, updated_at)
        VALUES ($1, $2::identity_type, $3, $4, $5, $6, true, $7, $7)
        RETURNING id,
                  identity_type as "identity_type: IdentityType",
                  external_id,
                  display_name,
                  metadata,
                  organization_id,
                  is_active,
                  created_at,
                  updated_at
        "#,
    )
    .bind(id)
    .bind(req.identity_type)
    .bind(req.external_id)
    .bind(req.display_name)
    .bind(metadata)
    .bind(req.organization_id)
    .bind(now)
    .fetch_one(db)
    .await?;

    Ok(identity)
}

async fn list_identities(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> impl IntoResponse {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).min(100);
    let offset = (page - 1) * per_page;

    match list_identities_impl(&state.db, offset, per_page, query.search).await {
        Ok((identities, total)) => {
            let response = PaginatedResponse::new(identities, total, page, per_page);
            (StatusCode::OK, Json(ApiResponse::success(response)))
        }
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<PaginatedResponse<Identity>>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn list_identities_impl(
    db: &PgPool,
    offset: i32,
    limit: i32,
    search: Option<String>,
) -> Result<(Vec<Identity>, i64)> {
    let search_pattern = search.map(|s| format!("%{}%", s));

    let identities = sqlx::query_as!(
        Identity,
        r#"
        SELECT id, identity_type as "identity_type: IdentityType", external_id, display_name, metadata, organization_id,
               is_active as "is_active!: bool",
               created_at as "created_at!: DateTime<Utc>",
               updated_at as "updated_at!: DateTime<Utc>"
        FROM identities
        WHERE is_active = true
        AND ($3::text IS NULL OR display_name ILIKE $3 OR external_id ILIKE $3)
        ORDER BY created_at DESC
        LIMIT $1 OFFSET $2
        "#,
        limit as i64,
        offset as i64,
        search_pattern,
    )
    .fetch_all(db)
    .await?;

    let total: i64 = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) as "count!"
        FROM identities
        WHERE is_active = true
        AND ($1::text IS NULL OR display_name ILIKE $1 OR external_id ILIKE $1)
        "#,
        search_pattern,
    )
    .fetch_one(db)
    .await?;

    Ok((identities, total))
}

async fn get_identity(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match get_identity_impl(&state.db, id).await {
        Ok(identity) => (StatusCode::OK, Json(ApiResponse::success(identity))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Identity>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn get_identity_impl(db: &PgPool, id: Uuid) -> Result<Identity> {
    let identity = sqlx::query_as!(
        Identity,
        r#"
        SELECT id, identity_type as "identity_type: IdentityType", external_id, display_name, metadata, organization_id,
               is_active as "is_active!: bool",
               created_at as "created_at!: DateTime<Utc>",
               updated_at as "updated_at!: DateTime<Utc>"
        FROM identities
        WHERE id = $1 AND is_active = true
        "#,
        id,
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| GuardRailError::IdentityNotFound(id.to_string()))?;

    Ok(identity)
}

async fn update_identity(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<serde_json::Value>,
) -> impl IntoResponse {
    match update_identity_impl(&state.db, id, req).await {
        Ok(identity) => (StatusCode::OK, Json(ApiResponse::success(identity))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Identity>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn update_identity_impl(
    db: &PgPool,
    id: Uuid,
    updates: serde_json::Value,
) -> Result<Identity> {
    let now = chrono::Utc::now();

    // Get current identity first
    let current = get_identity_impl(db, id).await?;

    // Apply updates
    let display_name = updates
        .get("display_name")
        .and_then(|v| v.as_str())
        .unwrap_or(&current.display_name);

    let metadata = updates.get("metadata").cloned().unwrap_or(current.metadata);

    let identity = sqlx::query_as!(
        Identity,
        r#"
        UPDATE identities
        SET display_name = $2, metadata = $3, updated_at = $4
        WHERE id = $1 AND is_active = true
        RETURNING id, identity_type as "identity_type: IdentityType", external_id, display_name, metadata, organization_id,
                  is_active as "is_active!: bool",
                  created_at as "created_at!: DateTime<Utc>",
                  updated_at as "updated_at!: DateTime<Utc>"
        "#,
        id,
        display_name,
        metadata,
        now,
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| GuardRailError::IdentityNotFound(id.to_string()))?;

    Ok(identity)
}

async fn delete_identity(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match delete_identity_impl(&state.db, id).await {
        Ok(_) => (StatusCode::NO_CONTENT, Json(ApiResponse::<()>::success(()))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<()>::error(e.error_code(), e.to_string())),
            )
        }
    }
}

async fn delete_identity_impl(db: &PgPool, id: Uuid) -> Result<()> {
    let now = chrono::Utc::now();

    let result = sqlx::query!(
        r#"
        UPDATE identities
        SET is_active = false, updated_at = $2
        WHERE id = $1 AND is_active = true
        "#,
        id,
        now,
    )
    .execute(db)
    .await?;

    if result.rows_affected() == 0 {
        return Err(GuardRailError::IdentityNotFound(id.to_string()));
    }

    Ok(())
}

async fn attach_key(
    State(state): State<Arc<AppState>>,
    Path(identity_id): Path<Uuid>,
    Json(req): Json<AttachKeyRequest>,
) -> impl IntoResponse {
    match attach_key_impl(&state.db, identity_id, req).await {
        Ok(key) => (StatusCode::CREATED, Json(ApiResponse::success(key))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<IdentityKey>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn attach_key_impl(
    db: &PgPool,
    identity_id: Uuid,
    req: AttachKeyRequest,
) -> Result<IdentityKey> {
    // Verify identity exists
    let _ = get_identity_impl(db, identity_id).await?;

    let id = Uuid::new_v4();
    let now = chrono::Utc::now();

    let key = sqlx::query_as::<_, IdentityKey>(
        r#"
        INSERT INTO identity_keys (id, identity_id, key_type, public_key, chain, label, is_primary, created_at)
        VALUES ($1, $2, $3::key_type, $4, $5, $6, false, $7)
        RETURNING id,
                  identity_id,
                  key_type as "key_type: KeyType",
                  public_key,
                  chain,
                  label,
                  is_primary as "is_primary!: bool",
                  verified_at,
                  created_at as "created_at!: DateTime<Utc>"
        "#,
    )
    .bind(id)
    .bind(identity_id)
    .bind(req.key_type)
    .bind(req.public_key)
    .bind(req.chain)
    .bind(req.label)
    .bind(now)
    .fetch_one(db)
    .await?;

    Ok(key)
}

async fn detach_key(
    State(state): State<Arc<AppState>>,
    Path((identity_id, key_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match detach_key_impl(&state.db, identity_id, key_id).await {
        Ok(_) => (StatusCode::NO_CONTENT, Json(ApiResponse::<()>::success(()))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<()>::error(e.error_code(), e.to_string())),
            )
        }
    }
}

async fn detach_key_impl(db: &PgPool, identity_id: Uuid, key_id: Uuid) -> Result<()> {
    let result = sqlx::query!(
        r#"
        DELETE FROM identity_keys
        WHERE id = $1 AND identity_id = $2
        "#,
        key_id,
        identity_id,
    )
    .execute(db)
    .await?;

    if result.rows_affected() == 0 {
        return Err(GuardRailError::IdentityNotFound(format!(
            "key {} for identity {}",
            key_id, identity_id
        )));
    }

    Ok(())
}

async fn add_credential(
    State(state): State<Arc<AppState>>,
    Path(identity_id): Path<Uuid>,
    Json(req): Json<AddCredentialRequest>,
) -> impl IntoResponse {
    match add_credential_impl(&state.db, identity_id, req).await {
        Ok(credential) => (StatusCode::CREATED, Json(ApiResponse::success(credential))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Credential>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn add_credential_impl(
    db: &PgPool,
    identity_id: Uuid,
    req: AddCredentialRequest,
) -> Result<Credential> {
    // Verify identity exists
    let _ = get_identity_impl(db, identity_id).await?;

    let id = Uuid::new_v4();
    let now = chrono::Utc::now();

    let credential = sqlx::query_as::<_, Credential>(
        r#"
        INSERT INTO credentials (id, identity_id, credential_type, provider, value, expires_at, verified_at, created_at, updated_at)
        VALUES ($1, $2, $3::credential_type, $4, $5, $6, $7, $7, $7)
        RETURNING id,
                  identity_id,
                  credential_type as "credential_type: CredentialType",
                  provider,
                  value,
                  expires_at,
                  verified_at,
                  created_at as "created_at!: DateTime<Utc>",
                  updated_at as "updated_at!: DateTime<Utc>"
        "#,
    )
    .bind(id)
    .bind(identity_id)
    .bind(req.credential_type)
    .bind(req.provider)
    .bind(req.value)
    .bind(req.expires_at)
    .bind(now)
    .fetch_one(db)
    .await?;

    Ok(credential)
}

async fn get_policy_attributes(
    State(state): State<Arc<AppState>>,
    Path(identity_id): Path<Uuid>,
    Json(req): Json<PolicyAttributesRequest>,
) -> impl IntoResponse {
    match get_policy_attributes_impl(&state.db, identity_id, req).await {
        Ok(attrs) => (StatusCode::OK, Json(ApiResponse::success(attrs))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<vc::PolicyAttributes>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn get_policy_attributes_impl(
    db: &PgPool,
    identity_id: Uuid,
    req: PolicyAttributesRequest,
) -> Result<vc::PolicyAttributes> {
    let _ = get_identity_impl(db, identity_id).await?;
    #[cfg(not(feature = "vc-credentials"))]
    let _ = &req;

    #[cfg(feature = "vc-credentials")]
    if let Some(presentation) = req.presentation {
        let has_bbs_proofs = presentation
            .get("bbsProofs")
            .and_then(|v| v.as_array())
            .is_some();

        if has_bbs_proofs {
            let verified = vc::verify_presentation(&presentation).map_err(|e| {
                GuardRailError::InvalidInput(format!("Invalid verifiable presentation: {}", e))
            })?;
            if !verified {
                return Err(GuardRailError::InvalidInput(
                    "Verifiable presentation proof verification failed".to_string(),
                ));
            }
        } else {
            for vc in presentation
                .get("verifiableCredential")
                .and_then(|v| v.as_array())
                .map_or(&[][..], |v| v.as_slice())
            {
                if !vc::verify_credential(vc.clone()).await.unwrap_or(false) {
                    return Err(GuardRailError::InvalidInput(
                        "Verifiable presentation contains invalid credential".to_string(),
                    ));
                }
            }
        }

        return vc::presentation_to_policy_attributes(&presentation).map_err(|e| {
            GuardRailError::InvalidInput(format!("Invalid verifiable presentation: {}", e))
        });
    }
    #[cfg(feature = "vc-credentials")]
    tracing::warn!("full disclosure used for policy attributes (no VP provided)");

    // Legacy: build from stored credentials (full disclosure for policy)
    let credentials = sqlx::query!(
        r#"
        SELECT credential_type as "credential_type: CredentialType", value
        FROM credentials
        WHERE identity_id = $1
        "#,
        identity_id,
    )
    .fetch_all(db)
    .await?;

    let mut kyc_level = None;
    let mut roles = Vec::new();
    let mut extra = serde_json::Map::new();
    for c in credentials {
        let v = &c.value;
        if let Some(lvl) = v.get("kyc_level").and_then(|x| x.as_u64()) {
            kyc_level = Some(lvl as u8);
        }
        if let Some(r) = v.get("role").and_then(|x| x.as_str()) {
            roles.push(r.to_string());
        }
        extra.insert(format!("{:?}", c.credential_type), v.clone());
    }
    Ok(vc::PolicyAttributes {
        kyc_level,
        age_verified: None,
        roles,
        extra: serde_json::Value::Object(extra),
    })
}

// ============================================================================
// Router
// ============================================================================

fn create_router(state: Arc<AppState>) -> Router {
    let auth_state = state.clone();
    Router::new()
        // Health check
        .route("/health", get(health)) // auth
        .route("/health/ready", get(health)) // auth
        .route("/health/live", get(live)) // auth
        // Identity CRUD
        .route("/api/v1/identities", post(create_identity))
        .route("/api/v1/identities", get(list_identities)) // auth
        .route("/api/v1/identities/:id", get(get_identity)) // auth
        .route("/api/v1/identities/:id", patch(update_identity))
        .route("/api/v1/identities/:id", delete(delete_identity))
        // Key management
        .route("/api/v1/identities/:id/keys", post(attach_key))
        .route("/api/v1/identities/:id/keys/:key_id", delete(detach_key))
        // Credential management
        .route("/api/v1/identities/:id/credentials", post(add_credential))
        .route(
            "/api/v1/identities/:id/credentials/policy-attributes",
            post(get_policy_attributes),
        )
        .with_state(state)
        .layer(middleware::from_fn_with_state(
            auth_state,
            internal_service_auth_middleware,
        ))
        .layer(TraceLayer::new_for_http())
}

// ============================================================================
// Main
// ============================================================================

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load environment variables
    dotenvy::dotenv().ok();
    let runtime_env = app_runtime_env();
    if is_structured_logging_env(&runtime_env) {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "identity_service=debug,tower_http=debug".into()),
            )
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "identity_service=debug,tower_http=debug".into()),
            )
            .with(tracing_subscriber::fmt::layer())
            .init();
    }

    let service_auth_secret = resolve_service_auth_secret(&runtime_env)?;
    let signature_max_skew_secs = std::env::var("REQUEST_SIGNATURE_MAX_SKEW_SECS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(300);

    // Database connection
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;
    sqlx::migrate!("../../supabase/migrations").run(&db).await?;

    tracing::info!("Connected to database");

    // Create app state
    let state = Arc::new(AppState {
        db,
        service_auth_secret,
        signature_max_skew_secs,
    });

    // Create router
    let app = create_router(state);

    // Start server
    let port = std::env::var("PORT").unwrap_or_else(|_| "3001".to_string());
    let bind_host = std::env::var("BIND_HOST")
        .or_else(|_| std::env::var("SERVICE_BIND_HOST"))
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    let addr = format!("{}:{}", bind_host, port);

    tracing::info!("Identity Service listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

const DEV_SERVICE_AUTH_SECRET_FALLBACK: &str =
    "dev_service_auth_secret_change_in_production_32bytes";

fn app_runtime_env() -> String {
    std::env::var("APP_ENV")
        .or_else(|_| std::env::var("RUST_ENV"))
        .or_else(|_| std::env::var("ENV"))
        .unwrap_or_else(|_| "development".to_string())
        .to_lowercase()
}

fn is_strict_secret_mode(runtime_env: &str) -> bool {
    !matches!(runtime_env, "dev" | "development" | "local" | "test")
}

fn is_structured_logging_env(runtime_env: &str) -> bool {
    matches!(runtime_env, "prod" | "production" | "staging")
}

fn resolve_service_auth_secret(runtime_env: &str) -> anyhow::Result<String> {
    match std::env::var("SERVICE_AUTH_SECRET") {
        Ok(secret)
            if !secret.trim().is_empty() && secret.trim() != DEV_SERVICE_AUTH_SECRET_FALLBACK =>
        {
            if is_strict_secret_mode(runtime_env) && secret.len() < 32 {
                anyhow::bail!(
                    "SERVICE_AUTH_SECRET must be at least 32 chars when APP_ENV='{}'",
                    runtime_env
                );
            }
            Ok(secret)
        }
        _ if is_strict_secret_mode(runtime_env) => anyhow::bail!(
            "SERVICE_AUTH_SECRET must be set and non-default when APP_ENV='{}'",
            runtime_env
        ),
        _ => Ok(DEV_SERVICE_AUTH_SECRET_FALLBACK.to_string()),
    }
}

#[cfg(test)]
mod tests;
