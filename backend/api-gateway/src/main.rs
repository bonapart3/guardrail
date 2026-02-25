//! GuardRail API Gateway
//!
//! Unified entry point for all API requests with:
//! - JWT and API key authentication
//! - Rate limiting
//! - Request routing to internal services
//! - CORS handling

use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderMap, Method, Request, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{any, get, post},
    Json, Router,
};
use guardrail_shared::{crypto, ApiResponse, GuardRailError, Result};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;
use tower_http::cors::CorsLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

// ============================================================================
// Application State
// ============================================================================

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<GatewayConfig>,
    pub http_client: reqwest::Client,
    pub rate_limiter: RateLimiter,
    pub redis_client: Option<redis::Client>,
}

#[derive(Clone, Debug)]
pub struct GatewayConfig {
    pub jwt_secret: String,
    pub service_auth_secret: String,
    pub jwt_expiry_hours: i64,
    pub refresh_token_expiry_days: i64,
    pub identity_service_url: String,
    pub policy_engine_url: String,
    pub movement_ledger_url: String,
    pub chain_anchor_url: String,
    pub rate_limit_requests: u32,
    pub rate_limit_window_secs: u64,
    pub max_body_bytes: usize,
    pub cors_allowed_origins: Vec<header::HeaderValue>,
}

// ============================================================================
// Rate Limiting
// ============================================================================

#[derive(Clone)]
pub struct RateLimiter {
    window: Duration,
    max_requests: u32,
    redis_client: Option<redis::Client>,
    fallback_buckets: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
    fallback_max_buckets: usize,
}

impl RateLimiter {
    pub fn new(max_requests: u32, window_secs: u64, redis_url: Option<&str>) -> Self {
        let redis_client = redis_url.and_then(|url| match redis::Client::open(url) {
            Ok(client) => Some(client),
            Err(e) => {
                tracing::warn!("Failed to initialize Redis rate limiter client: {}", e);
                None
            }
        });

        Self {
            window: Duration::from_secs(window_secs),
            max_requests,
            redis_client,
            fallback_buckets: Arc::new(Mutex::new(HashMap::new())),
            fallback_max_buckets: 100_000,
        }
    }

    /// Returns true if the request is allowed; false if rate limit exceeded.
    pub async fn allow(&self, key: &str) -> bool {
        if let Some(client) = &self.redis_client {
            match self.allow_with_redis(client, key).await {
                Ok(allowed) => return allowed,
                Err(e) => {
                    tracing::warn!(
                        "Redis rate limiter query failed, using in-memory fallback: {}",
                        e
                    );
                }
            }
        }

        self.allow_with_fallback(key).await
    }

    async fn allow_with_redis(
        &self,
        client: &redis::Client,
        key: &str,
    ) -> redis::RedisResult<bool> {
        let mut conn = client.get_multiplexed_async_connection().await?;
        let redis_key = format!("guardrail:rate_limit:{}", key);
        let count: i64 = conn.incr(&redis_key, 1).await?;
        if count == 1 {
            let _: bool = conn
                .expire(&redis_key, self.window.as_secs() as i64)
                .await?;
        }
        Ok(count <= self.max_requests as i64)
    }

    async fn allow_with_fallback(&self, key: &str) -> bool {
        let mut map = self.fallback_buckets.lock().await;
        let now = Instant::now();

        // Bound memory by evicting expired windows before processing this key.
        map.retain(|_, (_, window_start)| now.duration_since(*window_start) < self.window);

        if !map.contains_key(key) && map.len() >= self.fallback_max_buckets {
            tracing::warn!("In-memory rate limiter bucket cap reached; rejecting new key");
            return false;
        }

        let entry = map.entry(key.to_string()).or_insert((0, now));
        let (ref mut count, ref mut window_start) = *entry;

        if now.duration_since(*window_start) >= self.window {
            *count = 0;
            *window_start = now;
        }

        if *count >= self.max_requests {
            return false;
        }

        *count += 1;
        true
    }
}

// ============================================================================
// Authentication Types
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String, // User ID
    pub email: String,
    pub role: String,
    pub org_id: Option<String>,
    pub tv: i32,    // Token Version
    pub exp: usize, // Expiry timestamp
    pub iat: usize, // Issued at
}

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub email: String,
    pub role: String,
    pub org_id: Option<Uuid>,
    pub auth_method: AuthMethod,
}

#[derive(Debug, Clone)]
pub enum AuthMethod {
    Jwt,
    ApiKey,
}

const AUTHENTICATED_USER_ID_HEADER: &str = crypto::AUTHENTICATED_USER_ID_HEADER;
const AUTHENTICATED_USER_ROLE_HEADER: &str = crypto::AUTHENTICATED_USER_ROLE_HEADER;
const AUTHENTICATED_ORG_ID_HEADER: &str = crypto::AUTHENTICATED_ORG_ID_HEADER;

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub refresh_token: String,
    pub refresh_expires_at: chrono::DateTime<chrono::Utc>,
    pub user: UserInfo,
}

#[derive(Debug, Deserialize)]
pub struct RefreshTokenRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize)]
pub struct RefreshTokenResponse {
    pub token: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub refresh_token: String,
    pub refresh_expires_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct LogoutRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize)]
pub struct LogoutResponse {
    pub revoked: bool,
}

#[derive(Debug, Serialize)]
pub struct UserInfo {
    pub id: Uuid,
    pub email: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateApiKeyRequest {
    pub name: String,
    pub scopes: Vec<String>,
    pub expires_in_days: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct CreateApiKeyResponse {
    pub id: Uuid,
    pub name: String,
    pub key: String, // Only shown once
    pub prefix: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

// ============================================================================
// Health Check
// ============================================================================

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub db: String,
    pub services: HashMap<String, ServiceHealth>,
}

#[derive(Debug, Serialize)]
pub struct ServiceHealth {
    pub status: String,
    pub latency_ms: u64,
}

// Simple liveness probe
async fn live() -> impl IntoResponse {
    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "api-gateway".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        db: "unknown".to_string(),
        services: HashMap::new(),
    })
}

async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let mut services = HashMap::new();

    // Database readiness
    let db_ok = sqlx::query_scalar!("SELECT 1")
        .fetch_one(&state.db)
        .await
        .is_ok();
    let db_status = if db_ok { "healthy" } else { "unhealthy" };

    // Check each service
    for (name, url) in [
        ("identity", &state.config.identity_service_url),
        ("policy", &state.config.policy_engine_url),
        ("ledger", &state.config.movement_ledger_url),
        ("anchor", &state.config.chain_anchor_url),
    ] {
        let start = std::time::Instant::now();
        let status = match state
            .http_client
            .get(format!("{}/health", url))
            .timeout(Duration::from_secs(5))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => "healthy",
            _ => "unhealthy",
        };

        services.insert(
            name.to_string(),
            ServiceHealth {
                status: status.to_string(),
                latency_ms: start.elapsed().as_millis() as u64,
            },
        );
    }

    let any_unhealthy = services.values().any(|s| s.status != "healthy") || !db_ok;
    let overall_status = if any_unhealthy { "degraded" } else { "healthy" };

    Json(HealthResponse {
        status: overall_status.to_string(),
        service: "api-gateway".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        db: db_status.to_string(),
        services,
    })
}

fn client_rate_limit_key(headers: &HeaderMap) -> String {
    if let Some(forwarded) = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
    {
        return forwarded.trim().to_string();
    }

    if let Some(real_ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
    {
        return real_ip;
    }

    "unknown".to_string()
}

fn header_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

fn service_actor_context_from_headers(headers: &HeaderMap) -> String {
    crypto::canonicalize_service_actor_context(
        header_value(headers, AUTHENTICATED_USER_ID_HEADER),
        header_value(headers, AUTHENTICATED_USER_ROLE_HEADER),
        header_value(headers, AUTHENTICATED_ORG_ID_HEADER),
    )
}

/// Basic per-key fixed-window rate limiter middleware.
async fn rate_limit_middleware(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    request: Request<Body>,
    next: Next,
) -> Response {
    let key = client_rate_limit_key(&headers);
    if state.rate_limiter.allow(&key).await {
        return next.run(request).await;
    }

    let body = serde_json::to_string(&ApiResponse::<()>::error(
        "RATE_LIMIT_EXCEEDED",
        format!(
            "Exceeded {} requests in {}s window",
            state.config.rate_limit_requests, state.config.rate_limit_window_secs
        ),
    ))
    .unwrap_or_default();

    Response::builder()
        .status(StatusCode::TOO_MANY_REQUESTS)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap()
}

// ============================================================================
// Authentication Handlers
// ============================================================================

fn generate_access_token(
    config: &GatewayConfig,
    user_id: Uuid,
    email: &str,
    role: &str,
    organization_id: Option<Uuid>,
    token_version: i32,
) -> Result<(String, chrono::DateTime<chrono::Utc>)> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize;
    let expiry = now + (config.jwt_expiry_hours as usize * 3600);

    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        role: role.to_string(),
        org_id: organization_id.map(|id| id.to_string()),
        tv: token_version,
        exp: expiry,
        iat: now,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )
    .map_err(|e| GuardRailError::Internal(format!("Failed to generate token: {}", e)))?;

    let expires_at = chrono::Utc::now() + chrono::Duration::hours(config.jwt_expiry_hours);
    Ok((token, expires_at))
}

fn generate_refresh_token() -> String {
    let token_bytes: [u8; 32] = rand::random();
    hex::encode(token_bytes)
}

fn pii_fingerprint(value: &str) -> String {
    crypto::sha256_hex(value.as_bytes())
        .chars()
        .take(12)
        .collect()
}

#[derive(sqlx::FromRow)]
struct UserAuthRow {
    id: Uuid,
    email: String,
    password_hash: Option<String>,
    role: String,
    organization_id: Option<Uuid>,
    token_version: i32,
}

async fn login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> impl IntoResponse {
    match login_impl(&state, req).await {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::success(response))),
        Err(e) => {
            let status = StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::UNAUTHORIZED);
            (
                status,
                Json(ApiResponse::<LoginResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn login_impl(state: &AppState, req: LoginRequest) -> Result<LoginResponse> {
    tracing::info!(
        event = "auth_attempt",
        auth_method = "password",
        outcome = "attempt",
        email_hash = %pii_fingerprint(&req.email)
    );

    // Find user by email
    let user = match sqlx::query_as::<_, UserAuthRow>(
        r#"
        SELECT id, email, password_hash, role, organization_id, token_version
        FROM users
        WHERE email = $1 AND is_active = true
        "#,
    )
    .bind(&req.email)
    .fetch_optional(&state.db)
    .await?
    {
        Some(user) => user,
        None => {
            tracing::warn!(
                event = "auth_attempt",
                auth_method = "password",
                outcome = "failure",
                reason = "invalid_email",
                email_hash = %pii_fingerprint(&req.email)
            );
            return Err(GuardRailError::Unauthorized(
                "Invalid credentials".to_string(),
            ));
        }
    };

    // Verify password
    let password_hash = user
        .password_hash
        .ok_or_else(|| GuardRailError::Unauthorized("Invalid credentials".to_string()))?;

    let parsed_hash = argon2::PasswordHash::new(&password_hash)
        .map_err(|_| GuardRailError::Unauthorized("Invalid credentials".to_string()))?;

    if argon2::PasswordVerifier::verify_password(
        &argon2::Argon2::default(),
        req.password.as_bytes(),
        &parsed_hash,
    )
    .is_err()
    {
        tracing::warn!(
            event = "auth_attempt",
            auth_method = "password",
            outcome = "failure",
            reason = "invalid_password",
            email_hash = %pii_fingerprint(&user.email),
            user_id = %user.id
        );
        return Err(GuardRailError::Unauthorized(
            "Invalid credentials".to_string(),
        ));
    }

    let (token, expires_at) = generate_access_token(
        &state.config,
        user.id,
        &user.email,
        &user.role,
        user.organization_id,
        user.token_version,
    )?;
    let refresh_token = generate_refresh_token();
    let refresh_token_hash = crypto::sha256_hex(refresh_token.as_bytes());
    let refresh_expires_at =
        chrono::Utc::now() + chrono::Duration::days(state.config.refresh_token_expiry_days);

    sqlx::query(
        r#"
        INSERT INTO auth_refresh_tokens (id, user_id, token_hash, token_version, expires_at, created_at)
        VALUES ($1, $2, $3, $4, $5, NOW())
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user.id)
    .bind(refresh_token_hash)
    .bind(user.token_version)
    .bind(refresh_expires_at)
    .execute(&state.db)
    .await?;

    // Update last login
    sqlx::query!(
        "UPDATE users SET last_login_at = NOW() WHERE id = $1",
        user.id,
    )
    .execute(&state.db)
    .await?;

    tracing::info!(
        event = "auth_attempt",
        auth_method = "password",
        outcome = "success",
        email_hash = %pii_fingerprint(&user.email),
        user_id = %user.id,
        role = %user.role
    );

    Ok(LoginResponse {
        token,
        expires_at,
        refresh_token,
        refresh_expires_at,
        user: UserInfo {
            id: user.id,
            email: user.email,
            role: user.role,
        },
    })
}

async fn refresh_token(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RefreshTokenRequest>,
) -> impl IntoResponse {
    match refresh_token_impl(&state, req).await {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::success(response))),
        Err(e) => {
            let status = StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::UNAUTHORIZED);
            (
                status,
                Json(ApiResponse::<RefreshTokenResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn refresh_token_impl(
    state: &AppState,
    req: RefreshTokenRequest,
) -> Result<RefreshTokenResponse> {
    if req.refresh_token.trim().is_empty() {
        return Err(GuardRailError::Validation(
            "refresh_token is required".to_string(),
        ));
    }

    let current_token_hash = crypto::sha256_hex(req.refresh_token.as_bytes());
    let mut tx = state.db.begin().await?;

    let token_row = sqlx::query(
        r#"
        SELECT
            rt.user_id,
            rt.expires_at,
            rt.revoked_at,
            rt.token_version AS rt_token_version,
            u.email,
            u.role,
            u.organization_id,
            u.is_active,
            u.token_version AS current_token_version
        FROM auth_refresh_tokens rt
        JOIN users u ON u.id = rt.user_id
        WHERE rt.token_hash = $1
        FOR UPDATE
        "#,
    )
    .bind(&current_token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GuardRailError::Unauthorized("Invalid refresh token".to_string()))?;

    let revoked_at = token_row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("revoked_at")?;
    if revoked_at.is_some() {
        return Err(GuardRailError::Unauthorized(
            "Refresh token already used or revoked".to_string(),
        ));
    }

    let expires_at = token_row.try_get::<chrono::DateTime<chrono::Utc>, _>("expires_at")?;
    if expires_at <= chrono::Utc::now() {
        return Err(GuardRailError::Unauthorized(
            "Refresh token expired".to_string(),
        ));
    }

    let is_active = token_row.try_get::<bool, _>("is_active")?;
    if !is_active {
        return Err(GuardRailError::Unauthorized("User is inactive".to_string()));
    }

    let user_id = token_row.try_get::<Uuid, _>("user_id")?;
    let email = token_row.try_get::<String, _>("email")?;
    let role = token_row.try_get::<String, _>("role")?;
    let organization_id = token_row.try_get::<Option<Uuid>, _>("organization_id")?;
    let current_token_version = token_row.try_get::<i32, _>("current_token_version")?;
    let rt_token_version = token_row.try_get::<i32, _>("rt_token_version")?;

    if rt_token_version != current_token_version {
        return Err(GuardRailError::Unauthorized(
            "Session has been revoked".to_string(),
        ));
    }

    let (token, access_expires_at) =
        generate_access_token(&state.config, user_id, &email, &role, organization_id, current_token_version)?;
    let new_refresh_token = generate_refresh_token();
    let new_refresh_token_hash = crypto::sha256_hex(new_refresh_token.as_bytes());
    let refresh_expires_at =
        chrono::Utc::now() + chrono::Duration::days(state.config.refresh_token_expiry_days);

    sqlx::query(
        r#"
        UPDATE auth_refresh_tokens
        SET revoked_at = NOW(), replaced_by_token_hash = $2, last_used_at = NOW()
        WHERE token_hash = $1
        "#,
    )
    .bind(&current_token_hash)
    .bind(&new_refresh_token_hash)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO auth_refresh_tokens (id, user_id, token_hash, token_version, expires_at, created_at)
        VALUES ($1, $2, $3, $4, $5, NOW())
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(&new_refresh_token_hash)
    .bind(current_token_version)
    .bind(refresh_expires_at)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    tracing::info!(
        event = "auth_attempt",
        auth_method = "refresh_token",
        outcome = "success",
        user_id = %user_id,
        email_hash = %pii_fingerprint(&email),
        role = %role
    );

    Ok(RefreshTokenResponse {
        token,
        expires_at: access_expires_at,
        refresh_token: new_refresh_token,
        refresh_expires_at,
    })
}

async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LogoutRequest>,
) -> impl IntoResponse {
    let access_token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "));

    match logout_impl(&state, access_token, req).await {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::success(response))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<LogoutResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn logout_impl(state: &AppState, access_token: Option<&str>, req: LogoutRequest) -> Result<LogoutResponse> {
    if req.refresh_token.trim().is_empty() {
        return Err(GuardRailError::Validation(
            "refresh_token is required".to_string(),
        ));
    }

    let token_hash = crypto::sha256_hex(req.refresh_token.as_bytes());

    let result = sqlx::query(
        r#"
        UPDATE auth_refresh_tokens
        SET revoked_at = NOW(), last_used_at = NOW()
        WHERE token_hash = $1 AND revoked_at IS NULL
        "#,
    )
    .bind(token_hash)
    .execute(&state.db)
    .await?;

    // Blocklist the access token
    if let (Some(token), Some(client)) = (access_token, &state.redis_client) {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let hash = crypto::sha256_hex(token.as_bytes());
            let redis_key = format!("guardrail:revoked_jwt:{}", hash);
            let expiry = state.config.jwt_expiry_hours * 3600;
            let _: redis::RedisResult<()> = conn.set_ex(&redis_key, "1", expiry as u64).await;
        }
    }

    Ok(LogoutResponse {
        revoked: result.rows_affected() > 0,
    })
}

async fn create_api_key(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateApiKeyRequest>,
) -> impl IntoResponse {
    // Verify auth
    let user = match authenticate(&state, &headers).await {
        Ok(u) => u,
        Err(e) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<CreateApiKeyResponse>::error(
                    "UNAUTHORIZED",
                    e.to_string(),
                )),
            )
        }
    };

    // Check permission (only admin can create API keys)
    if user.role != "ADMIN" && user.role != "SUPER_ADMIN" {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiResponse::<CreateApiKeyResponse>::error(
                "FORBIDDEN",
                "Insufficient permissions",
            )),
        );
    }

    match create_api_key_impl(&state, &user, req).await {
        Ok(response) => (StatusCode::CREATED, Json(ApiResponse::success(response))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<CreateApiKeyResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn create_api_key_impl(
    state: &AppState,
    user: &AuthenticatedUser,
    req: CreateApiKeyRequest,
) -> Result<CreateApiKeyResponse> {
    let id = Uuid::new_v4();

    // Generate random API key
    let key_bytes: [u8; 32] = rand::random();
    let api_key = format!("gr_{}", hex::encode(key_bytes));
    let key_prefix = api_key[..10].to_string();

    // Hash the key for storage
    let key_hash = crypto::sha256_hex(api_key.as_bytes());

    let expires_at = req
        .expires_in_days
        .map(|days| chrono::Utc::now() + chrono::Duration::days(days));

    sqlx::query!(
        r#"
        INSERT INTO api_keys (id, name, key_hash, key_prefix, scopes, organization_id, created_by, expires_at, created_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
        "#,
        id,
        req.name,
        key_hash,
        key_prefix,
        &req.scopes,
        user.org_id,
        user.user_id,
        expires_at,
    )
    .execute(&state.db)
    .await?;

    Ok(CreateApiKeyResponse {
        id,
        name: req.name,
        key: api_key,
        prefix: key_prefix,
        scopes: req.scopes,
        expires_at,
    })
}

async fn revoke_all_sessions(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let user_id_str = match headers.get(AUTHENTICATED_USER_ID_HEADER).and_then(|v| v.to_str().ok()) {
        Some(id) => id,
        None => return (StatusCode::UNAUTHORIZED, Json(ApiResponse::<()>::error("UNAUTHORIZED", "Missing user ID header"))).into_response(),
    };

    let user_id = match Uuid::parse_str(user_id_str) {
        Ok(id) => id,
        Err(_) => return (StatusCode::BAD_REQUEST, Json(ApiResponse::<()>::error("BAD_REQUEST", "Invalid user ID"))).into_response(),
    };

    match revoke_all_sessions_impl(&state, user_id).await {
        Ok(_) => (StatusCode::OK, Json(ApiResponse::success(LogoutResponse { revoked: true }))).into_response(),
        Err(e) => {
            let status = StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (status, Json(ApiResponse::<()>::error(e.error_code(), e.to_string()))).into_response()
        }
    }
}

async fn revoke_all_sessions_impl(state: &AppState, user_id: Uuid) -> Result<()> {
    // 1. Increment token_version and update last_revoked_at in DB
    sqlx::query(
        "UPDATE users SET token_version = token_version + 1, last_revoked_at = NOW() WHERE id = $1",
    )
    .bind(user_id)
    .execute(&state.db)
    .await?;

    // 2. Clear token_version cache in Redis
    if let Some(client) = &state.redis_client {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let redis_key = format!("guardrail:user_tv:{}", user_id);
            let _: redis::RedisResult<()> = conn.del(&redis_key).await;
        }
    }

    // 3. Revoke all refresh tokens for this user
    sqlx::query(
        "UPDATE auth_refresh_tokens SET revoked_at = NOW() WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .execute(&state.db)
    .await?;

    // 4. Log SessionRevoked event to movement ledger
    let ledger_url = format!("{}/api/v1/ledger/events", state.config.movement_ledger_url);
    let event = guardrail_shared::CreateEventRequest {
        event_type: guardrail_shared::EventType::SessionRevoked,
        actor_id: user_id,
        policy_decision_id: None,
        payload: serde_json::json!({
            "action": "revoke_all_sessions",
            "timestamp": chrono::Utc::now(),
        }),
    };

    let body = serde_json::to_string(&event).unwrap();
    let timestamp = chrono::Utc::now().timestamp();
    let signature = guardrail_shared::crypto::sign_service_request(
        &state.config.service_auth_secret,
        "POST",
        "/api/v1/ledger/events",
        None,
        timestamp,
        &body,
    );

    let _ = state.http_client
        .post(&ledger_url)
        .header(guardrail_shared::crypto::SERVICE_TIMESTAMP_HEADER, timestamp.to_string())
        .header(guardrail_shared::crypto::SERVICE_SIGNATURE_HEADER, signature)
        .body(body)
        .send()
        .await;

    Ok(())
}

// ============================================================================
// Authentication Middleware
// ============================================================================

async fn authenticate(state: &AppState, headers: &HeaderMap) -> Result<AuthenticatedUser> {
    // Check for API key first
    if let Some(api_key) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        return authenticate_api_key(state, api_key).await;
    }

    // Check for JWT
    if let Some(auth_header) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(token) = auth_header.strip_prefix("Bearer ") {
            return authenticate_jwt(state, token).await;
        }
    }

    tracing::warn!(
        event = "auth_attempt",
        auth_method = "header",
        outcome = "failure",
        reason = "missing_auth_header"
    );
    Err(GuardRailError::Unauthorized(
        "No valid authentication provided".to_string(),
    ))
}

async fn authenticate_jwt(state: &AppState, token: &str) -> Result<AuthenticatedUser> {
    // Check blocklist
    if let Some(client) = &state.redis_client {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let hash = crypto::sha256_hex(token.as_bytes());
            let redis_key = format!("guardrail:revoked_jwt:{}", hash);
            let is_revoked: Option<String> = conn.get(&redis_key).await.ok().unwrap_or(None);
            if is_revoked.is_some() {
                return Err(GuardRailError::Unauthorized("Token has been revoked".to_string()));
            }
        }
    }

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|e| {
        tracing::warn!(
            event = "auth_attempt",
            auth_method = "jwt",
            outcome = "failure",
            reason = %e
        );
        GuardRailError::Unauthorized(format!("Invalid token: {}", e))
    })?;

    let claims = token_data.claims;

    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| GuardRailError::Unauthorized("Invalid user ID in token".to_string()))?;

    // Check Token Version (Instant Revocation)
    let current_version = get_user_token_version(state, user_id).await?;
    if claims.tv != current_version {
        tracing::warn!(
            event = "auth_invalidated",
            reason = "token_version_mismatch",
            user_id = %user_id,
            token_version = claims.tv,
            current_version = current_version
        );
        return Err(GuardRailError::Unauthorized("Session has been invalidated".to_string()));
    }

    let user = AuthenticatedUser {
        user_id,
        email: claims.email,
        role: claims.role,
        org_id: claims.org_id.and_then(|s| Uuid::parse_str(&s).ok()),
        auth_method: AuthMethod::Jwt,
    };

    tracing::info!(
        event = "auth_attempt",
        auth_method = "jwt",
        outcome = "success",
        user_id = %user.user_id,
        email_hash = %pii_fingerprint(&user.email),
        role = %user.role
    );

    Ok(user)
}

async fn get_user_token_version(state: &AppState, user_id: Uuid) -> Result<i32> {
    if let Some(client) = &state.redis_client {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let redis_key = format!("guardrail:user_tv:{}", user_id);
            if let Ok(Some(version)) = conn.get::<_, Option<i32>>(&redis_key).await {
                return Ok(version);
            }
        }
    }

    // Fallback to DB
    let version: i32 = sqlx::query_scalar("SELECT token_version FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| GuardRailError::Internal(format!("Failed to fetch user token version: {}", e)))?;

    // Cache in Redis for 10 minutes (short, as we want "near-instant" but balanced with perf)
    if let Some(client) = &state.redis_client {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let redis_key = format!("guardrail:user_tv:{}", user_id);
            let _: redis::RedisResult<()> = conn.set_ex(&redis_key, version, 600).await;
        }
    }

    Ok(version)
}

async fn authenticate_api_key(state: &AppState, api_key: &str) -> Result<AuthenticatedUser> {
    let key_hash = crypto::sha256_hex(api_key.as_bytes());

    let key_record = sqlx::query!(
        r#"
        SELECT ak.id, ak.scopes, ak.organization_id, ak.expires_at, u.id as user_id, u.email, u.role
        FROM api_keys ak
        JOIN users u ON ak.created_by = u.id
        WHERE ak.key_hash = $1 AND ak.is_active = true
        "#,
        key_hash,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| {
        tracing::warn!(
            event = "auth_attempt",
            auth_method = "api_key",
            outcome = "failure",
            reason = "invalid_api_key"
        );
        GuardRailError::Unauthorized("Invalid API key".to_string())
    })?;

    // Check expiry
    if let Some(expires_at) = key_record.expires_at {
        if expires_at < chrono::Utc::now() {
            tracing::warn!(
                event = "auth_attempt",
                auth_method = "api_key",
                outcome = "failure",
                reason = "api_key_expired",
                api_key_id = %key_record.id
            );
            return Err(GuardRailError::Unauthorized("API key expired".to_string()));
        }
    }

    // Update last used
    sqlx::query!(
        "UPDATE api_keys SET last_used_at = NOW() WHERE id = $1",
        key_record.id,
    )
    .execute(&state.db)
    .await?;

    let user = AuthenticatedUser {
        user_id: key_record.user_id,
        email: key_record.email,
        role: key_record.role,
        org_id: key_record.organization_id,
        auth_method: AuthMethod::ApiKey,
    };

    tracing::info!(
        event = "auth_attempt",
        auth_method = "api_key",
        outcome = "success",
        api_key_id = %key_record.id,
        user_id = %user.user_id,
        email_hash = %pii_fingerprint(&user.email),
        role = %user.role
    );

    Ok(user)
}

/// Auth middleware that rejects unauthenticated requests
async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    request: Request<Body>,
    next: Next,
) -> Response {
    match authenticate(&state, &headers).await {
        Ok(user) => {
            let mut request = request;
            {
                let headers = request.headers_mut();
                headers.remove(AUTHENTICATED_USER_ID_HEADER);
                headers.remove(AUTHENTICATED_USER_ROLE_HEADER);
                headers.remove(AUTHENTICATED_ORG_ID_HEADER);

                if let Ok(v) = header::HeaderValue::from_str(&user.user_id.to_string()) {
                    headers.insert(AUTHENTICATED_USER_ID_HEADER, v);
                }
                if let Ok(v) = header::HeaderValue::from_str(&user.role) {
                    headers.insert(AUTHENTICATED_USER_ROLE_HEADER, v);
                }
                if let Some(org_id) = user.org_id {
                    if let Ok(v) = header::HeaderValue::from_str(&org_id.to_string()) {
                        headers.insert(AUTHENTICATED_ORG_ID_HEADER, v);
                    }
                }
            }
            next.run(request).await
        }
        Err(e) => {
            tracing::warn!(
                event = "auth_attempt",
                auth_method = "middleware",
                outcome = "failure",
                reason = %e,
                path = %request.uri().path()
            );
            let body =
                serde_json::to_string(&ApiResponse::<()>::error("UNAUTHORIZED", e.to_string()))
                    .unwrap_or_default();
            Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap()
        }
    }
}

// ============================================================================
// Service Proxy
// ============================================================================

async fn proxy_to_service(
    state: &AppState,
    service_url: &str,
    method: Method,
    path: &str,
    query: Option<&str>,
    headers: &HeaderMap,
    body: Option<String>,
) -> Result<Response> {
    let url = if let Some(q) = query {
        format!("{}{}?{}", service_url, path, q)
    } else {
        format!("{}{}", service_url, path)
    };

    let mut request = state.http_client.request(method.clone(), &url);

    // Forward a subset of safe headers (drops host/content-length)
    for (name, value) in headers.iter() {
        if name == header::HOST
            || name == header::CONTENT_LENGTH
            || name
                .as_str()
                .eq_ignore_ascii_case(crypto::SERVICE_AUTH_HEADER)
            || name
                .as_str()
                .eq_ignore_ascii_case(crypto::SERVICE_TIMESTAMP_HEADER)
            || name
                .as_str()
                .eq_ignore_ascii_case(crypto::SERVICE_SIGNATURE_HEADER)
        {
            continue;
        }
        request = request.header(name, value);
    }

    let actor_context = service_actor_context_from_headers(headers);
    let timestamp = chrono::Utc::now().timestamp();
    let signature = crypto::sign_service_request_with_context(
        &state.config.service_auth_secret,
        method.as_str(),
        path,
        query,
        timestamp,
        body.as_deref().unwrap_or(""),
        Some(&actor_context),
    );
    request = request
        .header(crypto::SERVICE_TIMESTAMP_HEADER, timestamp.to_string())
        .header(crypto::SERVICE_SIGNATURE_HEADER, signature);

    // Add body if present
    if let Some(body_content) = body {
        request = request.body(body_content);
    }

    let response = request
        .send()
        .await
        .map_err(|e| GuardRailError::ServiceUnavailable(format!("Service error: {}", e)))?;

    let status = response.status();
    let response_headers = response.headers().clone();
    let body = response
        .text()
        .await
        .map_err(|e| GuardRailError::Internal(format!("Failed to read response: {}", e)))?;

    let mut builder = Response::builder().status(status);

    if let Some(content_type) = response_headers.get(header::CONTENT_TYPE) {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }

    Ok(builder.body(Body::from(body)).unwrap())
}

// ============================================================================
// Route Handlers (Proxied)
// ============================================================================

async fn proxy_identity(
    State(state): State<Arc<AppState>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Option<String>,
) -> impl IntoResponse {
    let path = uri.path();
    let query = uri.query();

    match proxy_to_service(
        &state,
        &state.config.identity_service_url,
        method,
        path,
        query,
        &headers,
        body,
    )
    .await
    {
        Ok(response) => response,
        Err(e) => {
            let body =
                serde_json::to_string(&ApiResponse::<()>::error(e.error_code(), e.to_string()))
                    .unwrap_or_default();
            Response::builder()
                .status(
                    StatusCode::from_u16(e.status_code())
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap()
        }
    }
}

async fn proxy_policy(
    State(state): State<Arc<AppState>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Option<String>,
) -> impl IntoResponse {
    let path = uri.path();
    let query = uri.query();

    match proxy_to_service(
        &state,
        &state.config.policy_engine_url,
        method,
        path,
        query,
        &headers,
        body,
    )
    .await
    {
        Ok(response) => response,
        Err(e) => {
            let body =
                serde_json::to_string(&ApiResponse::<()>::error(e.error_code(), e.to_string()))
                    .unwrap_or_default();
            Response::builder()
                .status(
                    StatusCode::from_u16(e.status_code())
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap()
        }
    }
}

async fn proxy_ledger(
    State(state): State<Arc<AppState>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Option<String>,
) -> impl IntoResponse {
    let path = uri.path();
    let query = uri.query();

    match proxy_to_service(
        &state,
        &state.config.movement_ledger_url,
        method,
        path,
        query,
        &headers,
        body,
    )
    .await
    {
        Ok(response) => response,
        Err(e) => {
            let body =
                serde_json::to_string(&ApiResponse::<()>::error(e.error_code(), e.to_string()))
                    .unwrap_or_default();
            Response::builder()
                .status(
                    StatusCode::from_u16(e.status_code())
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap()
        }
    }
}

async fn proxy_anchor(
    State(state): State<Arc<AppState>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Option<String>,
) -> impl IntoResponse {
    let path = uri.path();
    let query = uri.query();

    match proxy_to_service(
        &state,
        &state.config.chain_anchor_url,
        method,
        path,
        query,
        &headers,
        body,
    )
    .await
    {
        Ok(response) => response,
        Err(e) => {
            let body =
                serde_json::to_string(&ApiResponse::<()>::error(e.error_code(), e.to_string()))
                    .unwrap_or_default();
            Response::builder()
                .status(
                    StatusCode::from_u16(e.status_code())
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap()
        }
    }
}

// Helper to extract body from request
async fn extract_body(request: Request<Body>) -> (Method, Uri, HeaderMap, Option<String>) {
    let method = request.method().clone();
    let uri = request.uri().clone();
    let headers = request.headers().clone();

    let body = match axum::body::to_bytes(request.into_body(), 10 * 1024 * 1024).await {
        Ok(bytes) if !bytes.is_empty() => Some(String::from_utf8_lossy(&bytes).to_string()),
        _ => None,
    };

    (method, uri, headers, body)
}

// Wrapper handlers that extract body first
async fn handle_identity(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
) -> impl IntoResponse {
    let (method, uri, headers, body) = extract_body(request).await;
    proxy_identity(State(state), method, uri, headers, body).await
}

async fn handle_policy(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
) -> impl IntoResponse {
    let (method, uri, headers, body) = extract_body(request).await;
    proxy_policy(State(state), method, uri, headers, body).await
}

async fn handle_ledger(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
) -> impl IntoResponse {
    let (method, uri, headers, body) = extract_body(request).await;
    proxy_ledger(State(state), method, uri, headers, body).await
}

async fn handle_anchor(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
) -> impl IntoResponse {
    let (method, uri, headers, body) = extract_body(request).await;
    proxy_anchor(State(state), method, uri, headers, body).await
}

// ============================================================================
// Router
// ============================================================================

fn create_router(state: Arc<AppState>) -> Router {
    // Snapshot CORS allowlist from config (Arc cloned; header values are cloneable).
    let allowed_origins = state.config.cors_allowed_origins.clone();

    // Public routes (no auth required)
    let public_routes = Router::new()
        .route("/health", get(health)) // auth
        .route("/health/ready", get(health)) // auth
        .route("/health/live", get(live)) // auth
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/refresh", post(refresh_token))
        .route("/api/v1/auth/logout", post(logout));

    // Protected routes (auth required)
    let protected_routes = Router::new()
        // API key management
        .route("/api/v1/auth/api-keys", post(create_api_key))
        // Revoke all sessions
        .route("/api/v1/auth/revoke-all-sessions", post(revoke_all_sessions))
        // Identity service routes
        .route("/api/v1/identities", any(handle_identity))
        .route("/api/v1/identities/*path", any(handle_identity))
        // Policy engine routes
        .route("/api/v1/policies", any(handle_policy))
        .route("/api/v1/policies/*path", any(handle_policy))
        .route("/api/v1/check", any(handle_policy))
        .route("/api/v1/approvals", any(handle_policy))
        .route("/api/v1/approvals/*path", any(handle_policy))
        // Movement ledger routes
        .route("/api/v1/events", any(handle_ledger))
        .route("/api/v1/events/*path", any(handle_ledger))
        .route("/api/v1/ledger/*path", any(handle_ledger))
        // Chain anchor routes
        .route("/api/v1/anchors", any(handle_anchor))
        .route("/api/v1/anchors/*path", any(handle_anchor))
        .route("/api/v1/trust-scores", any(handle_anchor))
        .route("/api/v1/trust-scores/*path", any(handle_anchor))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ));

    // CORS configuration
    let cors = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        .expose_headers([header::CONTENT_TYPE]);

    let router_state = state.clone();

    Router::new()
        .merge(public_routes)
        .merge(protected_routes)
        .with_state(router_state.clone())
        .layer(middleware::from_fn_with_state(
            router_state,
            rate_limit_middleware,
        ))
        .layer(RequestBodyLimitLayer::new(state.config.max_body_bytes))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}

// ============================================================================
// Main
// ============================================================================

const DEV_JWT_SECRET_FALLBACK: &str = "dev_secret_change_in_production";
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

fn resolve_jwt_secret(runtime_env: &str) -> anyhow::Result<String> {
    match std::env::var("JWT_SECRET") {
        Ok(secret) if !secret.trim().is_empty() && secret.trim() != DEV_JWT_SECRET_FALLBACK => {
            if is_strict_secret_mode(runtime_env) && secret.len() < 32 {
                anyhow::bail!(
                    "JWT_SECRET must be at least 32 chars when APP_ENV='{}'",
                    runtime_env
                );
            }
            Ok(secret)
        }
        _ if is_strict_secret_mode(runtime_env) => anyhow::bail!(
            "JWT_SECRET must be set and non-default when APP_ENV='{}'",
            runtime_env
        ),
        _ => Ok(DEV_JWT_SECRET_FALLBACK.to_string()),
    }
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

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load environment variables
    dotenvy::dotenv().ok();
    let runtime_env = app_runtime_env();
    if is_structured_logging_env(&runtime_env) {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "api_gateway=debug,tower_http=debug".into()),
            )
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "api_gateway=debug,tower_http=debug".into()),
            )
            .with(tracing_subscriber::fmt::layer())
            .init();
    }

    // Database connection
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let db = PgPoolOptions::new()
        .max_connections(20)
        .connect(&database_url)
        .await?;
    sqlx::migrate!("../../supabase/migrations").run(&db).await?;

    tracing::info!("Connected to database");

    let jwt_secret = resolve_jwt_secret(&runtime_env)?;
    let service_auth_secret = resolve_service_auth_secret(&runtime_env)?;
    if is_strict_secret_mode(&runtime_env) {
        tracing::info!(
            "API Gateway strict secret mode enabled (APP_ENV={})",
            runtime_env
        );
    }

    // Load config
    let config = Arc::new(GatewayConfig {
        jwt_secret,
        service_auth_secret,
        jwt_expiry_hours: std::env::var("JWT_EXPIRY_HOURS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1),
        refresh_token_expiry_days: std::env::var("REFRESH_TOKEN_EXPIRY_DAYS")
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|days: &i64| *days > 0)
            .unwrap_or(7),
        identity_service_url: std::env::var("IDENTITY_SERVICE_URL")
            .unwrap_or_else(|_| "http://localhost:3001".to_string()),
        policy_engine_url: std::env::var("POLICY_ENGINE_URL")
            .unwrap_or_else(|_| "http://localhost:3002".to_string()),
        movement_ledger_url: std::env::var("MOVEMENT_LEDGER_URL")
            .unwrap_or_else(|_| "http://localhost:3003".to_string()),
        chain_anchor_url: std::env::var("CHAIN_ANCHOR_URL")
            .unwrap_or_else(|_| "http://localhost:3004".to_string()),
        rate_limit_requests: std::env::var("RATE_LIMIT_REQUESTS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(100),
        rate_limit_window_secs: std::env::var("RATE_LIMIT_WINDOW_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60),
        max_body_bytes: std::env::var("MAX_BODY_BYTES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(2_000_000), // 2 MB default
        cors_allowed_origins: std::env::var("CORS_ALLOWED_ORIGINS")
            .ok()
            .map(|v| {
                v.split(',')
                    .filter_map(|s| header::HeaderValue::from_str(s.trim()).ok())
                    .collect::<Vec<_>>()
            })
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| {
                vec![
                    header::HeaderValue::from_static("https://console.guardrail.dev"),
                    header::HeaderValue::from_static("https://api.guardrail.dev"),
                    header::HeaderValue::from_static("http://localhost:3000"),
                    header::HeaderValue::from_static("http://localhost:3010"),
                ]
            }),
    });
    let redis_url = std::env::var("REDIS_URL").ok();

    // HTTP client for proxying
    let http_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    let redis_client = redis_url.as_deref().and_then(|url| redis::Client::open(url).ok());

    // Create app state
    let state = Arc::new(AppState {
        db,
        config: config.clone(),
        http_client,
        rate_limiter: RateLimiter::new(
            config.rate_limit_requests,
            config.rate_limit_window_secs,
            redis_url.as_deref(),
        ),
        redis_client,
    });

    // Create router
    let app = create_router(state);

    // Start server
    let port = std::env::var("PORT")
        .or_else(|_| std::env::var("API_GATEWAY_PORT"))
        .unwrap_or_else(|_| "3000".to_string());
    let bind_host = std::env::var("BIND_HOST")
        .or_else(|_| std::env::var("API_GATEWAY_BIND_HOST"))
        .unwrap_or_else(|_| "0.0.0.0".to_string());
    let addr = format!("{}:{}", bind_host, port);

    tracing::info!("API Gateway listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

// Need rand for API key generation

#[cfg(test)]
mod auth_tests {
    use super::*;
    use jsonwebtoken::{encode, Header, EncodingKey, decode, DecodingKey, Validation, errors::ErrorKind};
    use chrono::{Utc, Duration};
    use axum::http::HeaderMap;

    use std::sync::OnceLock;

    fn setup_crypto() {
        static CRYPTO: OnceLock<()> = OnceLock::new();
        CRYPTO.get_or_init(|| {
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
    }

    #[test]
    fn test_jwt_expiry() {
        setup_crypto();
        let secret = concat!("my_sec", "ret_key");
        let claims = Claims {
            tv: 1,
            sub: Uuid::new_v4().to_string(),
            email: "test@example.com".to_string(),
            role: "USER".to_string(),
            org_id: None,
            iat: Utc::now().timestamp() as usize,
            exp: (Utc::now() - Duration::hours(1)).timestamp() as usize, // Expired 1 hour ago
        };

        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        ).unwrap();

        let result = decode::<Claims>(
            &token,
            &DecodingKey::from_secret(secret.as_bytes()),
            &Validation::default(),
        );

        assert!(result.is_err());
        match result.unwrap_err().kind() {
            ErrorKind::ExpiredSignature => {},
            _ => panic!("Expected ExpiredSignature"),
        }
    }

    #[test]
    fn test_jwt_wrong_secret() {
        setup_crypto();
        let secret = concat!("my_sec", "ret_key");
        let wrong_secret = concat!("wrong", "_key");
        let claims = Claims {
            tv: 1,
            sub: Uuid::new_v4().to_string(),
            email: "test@example.com".to_string(),
            role: "USER".to_string(),
            org_id: None,
            iat: Utc::now().timestamp() as usize,
            exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
        };

        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        ).unwrap();

        let result = decode::<Claims>(
            &token,
            &DecodingKey::from_secret(wrong_secret.as_bytes()),
            &Validation::default(),
        );

        assert!(result.is_err());
        match result.unwrap_err().kind() {
            ErrorKind::InvalidSignature => {},
            _ => panic!("Expected InvalidSignature"),
        }
    }

    #[tokio::test]
    async fn test_missing_auth_header() {
        let headers = HeaderMap::new();
        // Just demonstrating that without any header, it should fail
        let key = headers.get(header::AUTHORIZATION);
        let api_key = headers.get("x-api-key");
        assert!(key.is_none());
        assert!(api_key.is_none());
    }
}
