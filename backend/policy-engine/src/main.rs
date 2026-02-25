//! GuardRail Policy Engine
//!
//! Evaluates actions against Rego policies. When POLICY_WASM_PATH is set and
//! the wasm-policies feature is enabled, uses in-process Wasmtime (eWASM) for
//! sandboxed evaluation; otherwise uses regorus (in-process Rego) as fallback.

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, Method, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Duration, Utc};
use guardrail_shared::{
    Action, ActionContext, ActionType, ApiResponse, Approval, ApprovalStatus, CheckActionRequest,
    CreatePolicyRequest, CredentialType, Decision, EvaluatedPolicy, EventType, GuardRailError,
    IdentityType, PaginatedResponse, Policy, PolicyDecision, Result, AUTHENTICATED_ORG_ID_HEADER,
    AUTHENTICATED_USER_ID_HEADER, AUTHENTICATED_USER_ROLE_HEADER, SERVICE_SIGNATURE_HEADER,
    SERVICE_TIMESTAMP_HEADER,
};
use redis::AsyncCommands;
use regorus::Engine;
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use std::sync::Arc;
use tokio::sync::RwLock;

use policy_engine::wasm_runtime::{WasmEvalResult, WasmPolicyEngine};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

#[cfg(test)]
mod fuzz_tests;

// ============================================================================
// Application State
// ============================================================================

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub engine: Arc<RwLock<PolicyEngine>>,
    pub http_client: reqwest::Client,
    pub redis_client: Option<redis::Client>,
    pub movement_ledger_url: String,
    pub service_auth_secret: String,
    pub signature_max_skew_secs: i64,
}

/// Policy engine: optional in-process WASM (primary) + regorus fallback.
pub struct PolicyEngine {
    engine: Engine,
    loaded_policies: Vec<Uuid>,
    /// When set, eval uses WASM first (shadow mode: regorus still available for comparison).
    pub wasm_engine: Option<WasmPolicyEngine>,
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PolicyEngine {
    pub fn new() -> Self {
        Self {
            engine: Engine::new(),
            loaded_policies: Vec::new(),
            wasm_engine: None,
        }
    }

    /// Load pre-compiled WASM policy module (e.g. from `opa build --target wasm`).
    pub fn with_wasm(mut self, wasm_bytes: Vec<u8>) -> Result<Self> {
        let wasm_engine = WasmPolicyEngine::new(&wasm_bytes)?;
        self.wasm_engine = Some(wasm_engine);
        Ok(self)
    }

    /// Load a policy into the engine
    pub fn load_policy(&mut self, policy_id: Uuid, name: &str, rego_source: &str) -> Result<()> {
        // Create a unique module name for this policy
        let module_name = format!("policy/{}", name);

        self.engine
            .add_policy(module_name, rego_source.to_string())
            .map_err(|e| {
                GuardRailError::PolicyEvaluation(format!("Failed to load policy: {}", e))
            })?;

        self.loaded_policies.push(policy_id);
        Ok(())
    }

    /// Evaluate an action against loaded policies. Uses WASM when loaded (in-process);
    /// otherwise regorus. In dev, both paths can be compared (shadow mode).
    pub fn evaluate(&self, input: &serde_json::Value) -> Result<PolicyEvalResult> {
        if let Some(ref wasm) = self.wasm_engine {
            let r: WasmEvalResult = wasm.evaluate(input)?;
            return Ok(PolicyEvalResult {
                decision: r.decision,
                reasons: r.reasons,
                required_approvers: r.required_approvers,
            });
        }
        self.evaluate_regorus(input)
    }

    /// Regorus (in-process Rego) evaluation path.
    pub fn evaluate_regorus(&self, input: &serde_json::Value) -> Result<PolicyEvalResult> {
        let mut engine = self.engine.clone();
        let input_value = regorus::Value::from_json_str(&input.to_string()).map_err(|e| {
            GuardRailError::PolicyEvaluation(format!("Failed to parse input: {}", e))
        })?;
        engine.set_input(input_value);
        let query = "data.guardrail";
        let results = engine
            .eval_query(query.to_string(), false)
            .map_err(|e| GuardRailError::PolicyEvaluation(format!("Failed to evaluate: {}", e)))?;
        self.parse_decision(&results)
    }

    fn parse_decision(&self, results: &regorus::QueryResults) -> Result<PolicyEvalResult> {
        // Default to ALLOW if no policies match
        let mut decision = Decision::Allow;
        let mut reasons: Vec<String> = Vec::new();
        let mut required_approvers: Vec<String> = Vec::new();

        for result in results.result.iter() {
            // In regorus 0.2, bindings is a Value directly, not Option
            let bindings = &result.bindings;

            // Check for deny - try to get as object first
            if let Ok(obj) = bindings.as_object() {
                if let Some(deny) = obj.get(&regorus::Value::String("deny".into())) {
                    if let Ok(arr) = deny.as_array() {
                        if !arr.is_empty() {
                            decision = Decision::Deny;
                            for reason in arr {
                                if let Ok(s) = reason.as_string() {
                                    reasons.push(s.to_string());
                                }
                            }
                        }
                    } else if let Ok(deny_obj) = deny.as_object() {
                        for (k, v) in deny_obj {
                            if matches!(v.as_bool(), Ok(true)) {
                                decision = Decision::Deny;
                                if let Ok(s) = k.as_string() {
                                    reasons.push(s.to_string());
                                }
                            }
                        }
                    } else if matches!(deny.as_bool(), Ok(true)) {
                        decision = Decision::Deny;
                    }
                }

                if let Some(approval) = obj.get(&regorus::Value::String("require_approval".into()))
                {
                    if let Ok(arr) = approval.as_array() {
                        if !arr.is_empty() && decision != Decision::Deny {
                            decision = Decision::RequireApproval;
                            for approver in arr {
                                if let Ok(s) = approver.as_string() {
                                    required_approvers.push(s.to_string());
                                }
                            }
                        }
                    } else if let Ok(app_obj) = approval.as_object() {
                        for (k, v) in app_obj {
                            if matches!(v.as_bool(), Ok(true)) && decision != Decision::Deny {
                                decision = Decision::RequireApproval;
                                if let Ok(s) = k.as_string() {
                                    required_approvers.push(s.to_string());
                                }
                            }
                        }
                    } else if matches!(approval.as_bool(), Ok(true)) && decision != Decision::Deny {
                        decision = Decision::RequireApproval;
                    }
                }

                if let Some(r) = obj.get(&regorus::Value::String("reasons".into())) {
                    if let Ok(arr) = r.as_array() {
                        for reason in arr {
                            if let Ok(s) = reason.as_string() {
                                if !reasons.contains(&s.to_string()) {
                                    reasons.push(s.to_string());
                                }
                            }
                        }
                    }
                }
            }

            // Also check expressions for the evaluated value
            for expr in &result.expressions {
                if let Ok(obj) = expr.value.as_object() {
                    if let Some(deny) = obj.get(&regorus::Value::String("deny".into())) {
                        if let Ok(arr) = deny.as_array() {
                            if !arr.is_empty() {
                                decision = Decision::Deny;
                                for reason in arr {
                                    if let Ok(s) = reason.as_string() {
                                        reasons.push(s.to_string());
                                    }
                                }
                            }
                        } else if let Ok(deny_obj) = deny.as_object() {
                            for (k, v) in deny_obj {
                                if matches!(v.as_bool(), Ok(true)) {
                                    decision = Decision::Deny;
                                    if let Ok(s) = k.as_string() {
                                        reasons.push(s.to_string());
                                    }
                                }
                            }
                        } else if matches!(deny.as_bool(), Ok(true)) {
                            decision = Decision::Deny;
                        }
                    }

                    if let Some(approval) =
                        obj.get(&regorus::Value::String("require_approval".into()))
                    {
                        if let Ok(arr) = approval.as_array() {
                            if !arr.is_empty() && decision != Decision::Deny {
                                decision = Decision::RequireApproval;
                                for approver in arr {
                                    if let Ok(s) = approver.as_string() {
                                        required_approvers.push(s.to_string());
                                    }
                                }
                            }
                        } else if let Ok(app_obj) = approval.as_object() {
                            for (k, v) in app_obj {
                                if matches!(v.as_bool(), Ok(true)) && decision != Decision::Deny {
                                    decision = Decision::RequireApproval;
                                    if let Ok(s) = k.as_string() {
                                        required_approvers.push(s.to_string());
                                    }
                                }
                            }
                        } else if matches!(approval.as_bool(), Ok(true))
                            && decision != Decision::Deny
                        {
                            decision = Decision::RequireApproval;
                        }
                    }
                }
            }
        }

        Ok(PolicyEvalResult {
            decision,
            reasons,
            required_approvers,
        })
    }

    /// Reload all policies from database (WASM module is unchanged).
    pub fn clear(&mut self) {
        self.engine = Engine::new();
        self.loaded_policies.clear();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyEvalResult {
    pub decision: Decision,
    pub reasons: Vec<String>,
    pub required_approvers: Vec<String>,
}

// ============================================================================
// Request/Response Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<i32>,
    pub per_page: Option<i32>,
    pub active_only: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ApprovalListQuery {
    pub page: Option<i32>,
    pub per_page: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ApproveRequest {
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RejectRequest {
    pub reason: String,
}

const IDEMPOTENCY_KEY_HEADER: &str = "idempotency-key";
const CHECK_IDEMPOTENCY_TTL_HOURS: i64 = 24;
const CHECK_IDEMPOTENCY_REDIS_PREFIX: &str = "guardrail:check-idempotency";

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

#[derive(Debug, Serialize, Deserialize)]
struct CachedCheckDecisionEntry {
    request_hash: String,
    response_json: serde_json::Value,
}

#[derive(Debug, Deserialize)]
pub struct SimulateRequest {
    pub identity: serde_json::Value,
    pub action: Action,
    pub context: ActionContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentBehavior {
    FlashLoanArbitrage,
    RwaCustodySweep,
    MarketMaking,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AgentSpec {
    pub label: String,
    pub identity: serde_json::Value,
    pub behavior: AgentBehavior,
    pub base_amount: Option<f64>,
    pub asset: Option<String>,
    pub target_addresses: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct SimulateAgentsRequest {
    pub agents: Vec<AgentSpec>,
    pub steps_per_agent: Option<u32>,
    pub solana_rpc_url: Option<String>,
    pub freeze_deny_threshold: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct AgentActionDecision {
    pub step: u32,
    pub action_type: ActionType,
    pub amount: Option<String>,
    pub target_address: Option<String>,
    pub decision: Decision,
    pub reasons: Vec<String>,
    pub required_approvers: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AgentRunSummary {
    pub label: String,
    pub behavior: AgentBehavior,
    pub allow_count: u32,
    pub require_approval_count: u32,
    pub deny_count: u32,
    pub actions: Vec<AgentActionDecision>,
}

#[derive(Debug, Serialize)]
pub struct SimulateAgentsResponse {
    pub policy_id: Uuid,
    pub evaluated_at: DateTime<Utc>,
    pub solana_slot: Option<u64>,
    pub total_actions: u32,
    pub allow_count: u32,
    pub require_approval_count: u32,
    pub deny_count: u32,
    pub freeze_recommended: bool,
    pub agent_runs: Vec<AgentRunSummary>,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub loaded_policies: usize,
}

// ============================================================================
// Handlers
// ============================================================================

async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let engine = state.engine.read().await;
    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "policy-engine".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        loaded_policies: engine.loaded_policies.len(),
    })
}

async fn live() -> impl IntoResponse {
    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "policy-engine".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        loaded_policies: 0,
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

async fn create_policy(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreatePolicyRequest>,
) -> impl IntoResponse {
    match create_policy_impl(&state, req).await {
        Ok(policy) => (StatusCode::CREATED, Json(ApiResponse::success(policy))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Policy>::error(e.error_code(), e.to_string())),
            )
        }
    }
}

async fn create_policy_impl(state: &AppState, req: CreatePolicyRequest) -> Result<Policy> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let version = "1.0.0".to_string();

    // Validate Rego syntax by trying to load it
    {
        let mut test_engine = PolicyEngine::new();
        test_engine.load_policy(id, &req.name, &req.rego_source)?;
    }

    let policy = sqlx::query_as!(
        Policy,
        r#"
        INSERT INTO policies (id, name, description, version, rego_source, is_active, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, true, $6, $6)
        RETURNING id,
                  name,
                  description,
                  version,
                  rego_source,
                  is_active as "is_active!: bool",
                  created_by as "created_by?: Uuid",
                  created_at as "created_at!: DateTime<Utc>",
                  updated_at as "updated_at!: DateTime<Utc>"
        "#,
        id,
        req.name,
        req.description,
        version,
        req.rego_source,
        now,
    )
    .fetch_one(&state.db)
    .await?;

    // Load into active engine
    {
        let mut engine = state.engine.write().await;
        engine.load_policy(id, &policy.name, &policy.rego_source)?;
    }

    Ok(policy)
}

async fn list_policies(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> impl IntoResponse {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).min(100);
    let offset = (page - 1) * per_page;
    let active_only = query.active_only.unwrap_or(true);

    match list_policies_impl(&state.db, offset, per_page, active_only).await {
        Ok((policies, total)) => {
            let response = PaginatedResponse::new(policies, total, page, per_page);
            (StatusCode::OK, Json(ApiResponse::success(response)))
        }
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<PaginatedResponse<Policy>>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn list_policies_impl(
    db: &PgPool,
    offset: i32,
    limit: i32,
    active_only: bool,
) -> Result<(Vec<Policy>, i64)> {
    let policies = sqlx::query_as!(
        Policy,
        r#"
        SELECT id,
               name,
               description,
               version,
               rego_source,
               is_active as "is_active!: bool",
               created_by as "created_by?: Uuid",
               created_at as "created_at!: DateTime<Utc>",
               updated_at as "updated_at!: DateTime<Utc>"
        FROM policies
        WHERE ($3::boolean = false OR is_active = true)
        ORDER BY created_at DESC
        LIMIT $1 OFFSET $2
        "#,
        limit as i64,
        offset as i64,
        active_only,
    )
    .fetch_all(db)
    .await?;

    let total: i64 = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) as "count!"
        FROM policies
        WHERE ($1::boolean = false OR is_active = true)
        "#,
        active_only,
    )
    .fetch_one(db)
    .await?;

    Ok((policies, total))
}

async fn get_policy(State(state): State<Arc<AppState>>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match get_policy_impl(&state.db, id).await {
        Ok(policy) => (StatusCode::OK, Json(ApiResponse::success(policy))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Policy>::error(e.error_code(), e.to_string())),
            )
        }
    }
}

async fn get_policy_impl(db: &PgPool, id: Uuid) -> Result<Policy> {
    let policy = sqlx::query_as!(
        Policy,
        r#"
        SELECT id,
               name,
               description,
               version,
               rego_source,
               is_active as "is_active!: bool",
               created_by as "created_by?: Uuid",
               created_at as "created_at!: DateTime<Utc>",
               updated_at as "updated_at!: DateTime<Utc>"
        FROM policies
        WHERE id = $1
        "#,
        id,
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| GuardRailError::PolicyNotFound(id.to_string()))?;

    Ok(policy)
}

async fn check_action(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(req): Json<CheckActionRequest>,
) -> impl IntoResponse {
    let request_identity_id = req.identity_id;

    let idempotency_key = headers
        .get(IDEMPOTENCY_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .map(|v| v.to_string());

    let request_hash = match idempotency_key.as_ref() {
        Some(_) => match serde_json::to_string(&req) {
            Ok(s) => Some(guardrail_shared::sha256_hex(s.as_bytes())),
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiResponse::<PolicyDecision>::error(
                        "INTERNAL_ERROR",
                        format!("Failed to serialize request for idempotency hashing: {}", e),
                    )),
                );
            }
        },
        None => None,
    };

    if let (Some(key), Some(hash)) = (idempotency_key.as_ref(), request_hash.as_deref()) {
        match fetch_cached_check_decision(&state, request_identity_id, key).await {
            Ok(Some((cached_hash, cached_response))) => {
                if cached_hash != hash {
                    return (
                        StatusCode::CONFLICT,
                        Json(ApiResponse::<PolicyDecision>::error(
                            "IDEMPOTENCY_KEY_REUSE",
                            "Idempotency key was previously used with a different request payload",
                        )),
                    );
                }

                let cached_decision: PolicyDecision = match serde_json::from_value(cached_response)
                {
                    Ok(v) => v,
                    Err(e) => {
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(ApiResponse::<PolicyDecision>::error(
                                "INTERNAL_ERROR",
                                format!("Corrupt idempotency cache payload: {}", e),
                            )),
                        );
                    }
                };

                return (StatusCode::OK, Json(ApiResponse::success(cached_decision)));
            }
            Ok(None) => {}
            Err(e) => {
                let status = StatusCode::from_u16(e.status_code())
                    .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                return (
                    status,
                    Json(ApiResponse::<PolicyDecision>::error(
                        e.error_code(),
                        e.to_string(),
                    )),
                );
            }
        }
    }

    match check_action_impl(&state, req).await {
        Ok(decision) => {
            if let (Some(key), Some(hash)) = (idempotency_key.as_ref(), request_hash.as_deref()) {
                if let Err(e) =
                    cache_check_decision(&state, request_identity_id, key, hash, &decision).await
                {
                    let status = StatusCode::from_u16(e.status_code())
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                    return (
                        status,
                        Json(ApiResponse::<PolicyDecision>::error(
                            e.error_code(),
                            e.to_string(),
                        )),
                    );
                }
            }
            (StatusCode::OK, Json(ApiResponse::success(decision)))
        }
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<PolicyDecision>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn fetch_cached_check_decision(
    state: &AppState,
    identity_id: Uuid,
    idempotency_key: &str,
) -> Result<Option<(String, serde_json::Value)>> {
    let redis_key = format!(
        "{}:{}:{}",
        CHECK_IDEMPOTENCY_REDIS_PREFIX, identity_id, idempotency_key
    );

    if let Some(client) = &state.redis_client {
        match client.get_multiplexed_async_connection().await {
            Ok(mut conn) => {
                let cached: redis::RedisResult<Option<String>> = conn.get(&redis_key).await;
                match cached {
                    Ok(Some(payload)) => {
                        match serde_json::from_str::<CachedCheckDecisionEntry>(&payload) {
                            Ok(entry) => {
                                return Ok(Some((entry.request_hash, entry.response_json)));
                            }
                            Err(e) => {
                                tracing::warn!(
                                    "Ignoring malformed Redis idempotency cache entry: {}",
                                    e
                                );
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        tracing::warn!("Redis idempotency cache read failed: {}", e);
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Redis connection for idempotency cache failed: {}", e);
            }
        }
    }

    let now = Utc::now();
    let row = sqlx::query(
        r#"
        SELECT request_hash, response_json
        FROM check_action_idempotency
        WHERE idempotency_key = $1
          AND identity_id = $2
          AND expires_at > $3
        "#,
    )
    .bind(idempotency_key)
    .bind(identity_id)
    .bind(now)
    .fetch_optional(&state.db)
    .await?;

    if let Some(row) = row {
        let request_hash = row.try_get::<String, _>("request_hash")?;
        let response_json = row.try_get::<serde_json::Value, _>("response_json")?;

        if let Some(client) = &state.redis_client {
            let entry = CachedCheckDecisionEntry {
                request_hash: request_hash.clone(),
                response_json: response_json.clone(),
            };
            let ttl_secs = (CHECK_IDEMPOTENCY_TTL_HOURS * 3600) as u64;
            if let Ok(payload) = serde_json::to_string(&entry) {
                if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
                    let set_result: redis::RedisResult<()> =
                        conn.set_ex(&redis_key, payload, ttl_secs).await;
                    if let Err(e) = set_result {
                        tracing::warn!("Redis idempotency cache write-through failed: {}", e);
                    }
                }
            }
        }

        Ok(Some((request_hash, response_json)))
    } else {
        Ok(None)
    }
}

async fn cache_check_decision(
    state: &AppState,
    identity_id: Uuid,
    idempotency_key: &str,
    request_hash: &str,
    decision: &PolicyDecision,
) -> Result<()> {
    let now = Utc::now();
    let expires_at = now + Duration::hours(CHECK_IDEMPOTENCY_TTL_HOURS);
    let response_json = serde_json::to_value(decision)?;

    let result = sqlx::query(
        r#"
        INSERT INTO check_action_idempotency (
            idempotency_key,
            identity_id,
            request_hash,
            response_json,
            created_at,
            expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (idempotency_key, identity_id)
        DO UPDATE
        SET request_hash = EXCLUDED.request_hash,
            response_json = EXCLUDED.response_json,
            created_at = EXCLUDED.created_at,
            expires_at = EXCLUDED.expires_at
        WHERE check_action_idempotency.request_hash = EXCLUDED.request_hash
           OR check_action_idempotency.expires_at <= NOW()
        "#,
    )
    .bind(idempotency_key)
    .bind(identity_id)
    .bind(request_hash)
    .bind(&response_json)
    .bind(now)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    if result.rows_affected() == 0 {
        return Err(GuardRailError::Conflict(
            "Idempotency key reuse with different request payload".to_string(),
        ));
    }

    if let Some(client) = &state.redis_client {
        let redis_key = format!(
            "{}:{}:{}",
            CHECK_IDEMPOTENCY_REDIS_PREFIX, identity_id, idempotency_key
        );
        let entry = CachedCheckDecisionEntry {
            request_hash: request_hash.to_string(),
            response_json,
        };
        let ttl_secs = (CHECK_IDEMPOTENCY_TTL_HOURS * 3600) as u64;

        match serde_json::to_string(&entry) {
            Ok(payload) => match client.get_multiplexed_async_connection().await {
                Ok(mut conn) => {
                    let set_result: redis::RedisResult<()> =
                        conn.set_ex(&redis_key, payload, ttl_secs).await;
                    if let Err(e) = set_result {
                        tracing::warn!("Redis idempotency cache write failed: {}", e);
                    }
                }
                Err(e) => {
                    tracing::warn!("Redis connection for idempotency cache failed: {}", e);
                }
            },
            Err(e) => {
                tracing::warn!("Failed to serialize idempotency cache payload: {}", e);
            }
        }
    }

    Ok(())
}

async fn check_action_impl(state: &AppState, req: CheckActionRequest) -> Result<PolicyDecision> {
    // Get identity with credentials
    let identity = sqlx::query!(
        r#"
        SELECT id,
               identity_type as "identity_type: IdentityType",
               display_name,
               metadata,
               organization_id
        FROM identities
        WHERE id = $1 AND is_active = true
        "#,
        req.identity_id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| GuardRailError::IdentityNotFound(req.identity_id.to_string()))?;

    // Get credentials for identity
    let credentials = sqlx::query!(
        r#"
        SELECT credential_type as "credential_type: CredentialType", provider, value
        FROM credentials
        WHERE identity_id = $1
        "#,
        req.identity_id,
    )
    .fetch_all(&state.db)
    .await?;

    // Build input for policy evaluation.
    // Keep both `type` and `identity_type` for compatibility across policy packs.
    let input = serde_json::json!({
        "identity": {
            "id": identity.id.to_string(),
            "type": identity.identity_type,
            "identity_type": identity.identity_type,
            "display_name": identity.display_name,
            "metadata": identity.metadata,
            "credentials": credentials.iter().map(|c| serde_json::json!({
                "type": c.credential_type,
                "credential_type": c.credential_type,
                "provider": c.provider,
                "value": c.value,
            })).collect::<Vec<_>>(),
        },
        "action": req.action,
        "context": req.context,
    });

    // Evaluate policies
    let eval_result = {
        let engine = state.engine.read().await;
        engine.evaluate(&input)?
    };
    let decision = eval_result.decision;
    let reasons = eval_result.reasons.clone();
    let required_approvers = eval_result.required_approvers.clone();

    // Snapshot all active policies for decision provenance recording.
    let active_policy_rows = sqlx::query(
        r#"
        SELECT id, version
        FROM policies
        WHERE is_active = true
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&state.db)
    .await?;
    let active_policies: Vec<(Uuid, String)> = active_policy_rows
        .into_iter()
        .map(|row| {
            let id = row.try_get::<Uuid, _>("id")?;
            let version = row.try_get::<String, _>("version")?;
            Ok((id, version))
        })
        .collect::<std::result::Result<_, sqlx::Error>>()?;
    let primary_policy = active_policies.first();
    let primary_policy_id = primary_policy.map(|(id, _)| *id);
    let primary_policy_version = primary_policy.map(|(_, version)| version.clone());

    let decision_id = Uuid::new_v4();
    let now = chrono::Utc::now();

    // Record decision in database
    if let (Some(policy_id), Some(policy_version)) =
        (primary_policy_id, primary_policy_version.clone())
    {
        sqlx::query(
            r#"
            INSERT INTO policy_decisions (id, identity_id, policy_id, policy_version, action_type, action_payload, context, decision, reasons, required_approvers, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8::decision, $9, $10, $11)
            "#,
        )
        .bind(decision_id)
        .bind(req.identity_id)
        .bind(policy_id)
        .bind(policy_version)
        .bind(format!("{:?}", req.action.action_type))
        .bind(serde_json::to_value(&req.action)?)
        .bind(serde_json::to_value(&req.context)?)
        .bind(decision)
        .bind(&reasons)
        .bind(&required_approvers)
        .bind(now)
        .execute(&state.db)
        .await?;

        for (evaluation_order, (policy_id, policy_version)) in active_policies.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO policy_decision_evaluations (decision_id, policy_id, policy_version, evaluation_order, created_at)
                VALUES ($1, $2, $3, $4, $5)
                ON CONFLICT (decision_id, policy_id, policy_version) DO NOTHING
                "#,
            )
            .bind(decision_id)
            .bind(*policy_id)
            .bind(policy_version)
            .bind(evaluation_order as i32)
            .bind(now)
            .execute(&state.db)
            .await?;
        }
    }

    // Create approval records when required
    if decision == Decision::RequireApproval {
        if primary_policy_id.is_none() {
            return Err(GuardRailError::PolicyEvaluation(
                "Cannot create approval workflow without an active policy record".to_string(),
            ));
        }

        let roles = if required_approvers.is_empty() {
            vec!["risk_officer".to_string()]
        } else {
            required_approvers.clone()
        };

        let mut action_json = serde_json::to_value(&req.action)?;
        if let serde_json::Value::Object(ref mut map) = action_json {
            map.insert(
                "reasons".to_string(),
                serde_json::Value::Array(
                    eval_result
                        .reasons
                        .iter()
                        .cloned()
                        .map(serde_json::Value::String)
                        .collect(),
                ),
            );
            map.insert(
                "required_approvers".to_string(),
                serde_json::Value::Array(
                    eval_result
                        .required_approvers
                        .iter()
                        .cloned()
                        .map(serde_json::Value::String)
                        .collect(),
                ),
            );
        }

        let expires_at = now + Duration::hours(24);

        for role in roles {
            sqlx::query(
                r#"
                INSERT INTO approvals (id, decision_id, identity_id, action, required_role, status, approved_by, approved_at, rejection_reason, expires_at, organization_id, created_at)
                VALUES ($1, $2, $3, $4, $5, 'PENDING', NULL, NULL, NULL, $6, $7, $8)
                "#,
            )
            .bind(Uuid::new_v4())
            .bind(decision_id)
            .bind(req.identity_id)
            .bind(&action_json)
            .bind(role)
            .bind(expires_at)
            .bind(identity.organization_id)
            .bind(now)
            .execute(&state.db)
            .await?;
        }
    }

    let output = serde_json::json!({
        "decision": decision,
        "reasons": reasons.clone(),
        "required_approvers": required_approvers.clone(),
    });
    let input_hash = guardrail_shared::sha256_hex(serde_json::to_string(&input)?.as_bytes());
    let output_hash = guardrail_shared::sha256_hex(serde_json::to_string(&output)?.as_bytes());

    if let Err(e) = record_policy_decision_event(
        state,
        req.identity_id,
        decision_id,
        serde_json::json!({
            "decision_id": decision_id,
            "policy_id": primary_policy_id,
            "policy_version": primary_policy_version.clone(),
            "evaluated_policies": active_policies.iter().map(|(policy_id, policy_version)| serde_json::json!({
                "policy_id": policy_id,
                "policy_version": policy_version,
            })).collect::<Vec<_>>(),
            "decision": decision,
            "input_hash": input_hash,
            "output_hash": output_hash,
            "reasons": reasons,
            "required_approvers": required_approvers,
            "timestamp": now,
        }),
    )
    .await
    {
        tracing::warn!("Failed to record decision event in movement-ledger: {}", e);
    }

    Ok(PolicyDecision {
        decision_id,
        decision,
        reasons: eval_result.reasons,
        required_approvers: eval_result.required_approvers,
        policy_id: primary_policy_id.unwrap_or(Uuid::nil()),
        policy_version: primary_policy_version.unwrap_or_default(),
        evaluated_policies: active_policies
            .iter()
            .map(|(policy_id, policy_version)| EvaluatedPolicy {
                policy_id: *policy_id,
                policy_version: policy_version.clone(),
            })
            .collect(),
        evaluated_at: now,
    })
}

async fn list_approvals(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ApprovalListQuery>,
) -> impl IntoResponse {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) as i64 * per_page as i64;

    let status_opt: Option<ApprovalStatus> =
        query
            .status
            .as_ref()
            .and_then(|s| match s.to_ascii_uppercase().as_str() {
                "PENDING" => Some(ApprovalStatus::Pending),
                "APPROVED" => Some(ApprovalStatus::Approved),
                "REJECTED" => Some(ApprovalStatus::Rejected),
                "EXPIRED" => Some(ApprovalStatus::Expired),
                _ => None,
            });

    let total = match sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) FROM approvals
        WHERE ($1::approval_status IS NULL OR status = $1)
        "#,
        status_opt as Option<ApprovalStatus>,
    )
    .fetch_one(&state.db)
    .await
    {
        Ok(count) => count.unwrap_or(0),
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::<PaginatedResponse<Approval>>::error(
                    "DB_ERROR",
                    e.to_string(),
                )),
            )
        }
    };

    let approvals = match sqlx::query_as!(
        Approval,
        r#"
        SELECT
            id,
            decision_id,
            identity_id,
            action,
            required_role,
            status as "status!: ApprovalStatus",
            approved_by as "approved_by?: Uuid",
            approved_at as "approved_at?: DateTime<Utc>",
            rejection_reason,
            expires_at as "expires_at!: DateTime<Utc>",
            created_at as "created_at!: DateTime<Utc>"
        FROM approvals
        WHERE ($1::approval_status IS NULL OR status = $1)
        ORDER BY created_at DESC
        LIMIT $2 OFFSET $3
        "#,
        status_opt as Option<ApprovalStatus>,
        per_page as i64,
        offset as i64,
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::<PaginatedResponse<Approval>>::error(
                    "DB_ERROR",
                    e.to_string(),
                )),
            )
        }
    };

    let response = PaginatedResponse::new(approvals, total as i64, page, per_page);
    (StatusCode::OK, Json(ApiResponse::success(response)))
}

fn authenticated_user_id_from_headers(headers: &axum::http::HeaderMap) -> Result<Uuid> {
    let raw = headers
        .get(AUTHENTICATED_USER_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            GuardRailError::Unauthorized("Missing authenticated user header".to_string())
        })?;

    Uuid::parse_str(raw)
        .map_err(|_| GuardRailError::Unauthorized("Invalid authenticated user header".to_string()))
}

fn authenticated_user_role_from_headers(headers: &axum::http::HeaderMap) -> Result<String> {
    headers
        .get(AUTHENTICATED_USER_ROLE_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|role| role.trim().to_string())
        .filter(|role| !role.is_empty())
        .ok_or_else(|| GuardRailError::Unauthorized("Missing authenticated role header".to_string()))
}

fn can_process_approval(actor_role: &str, required_role: &str) -> bool {
    actor_role.eq_ignore_ascii_case("super_admin")
        || actor_role.eq_ignore_ascii_case(required_role)
}

async fn approve_approval(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(_req): Json<ApproveRequest>,
) -> impl IntoResponse {
    let now = chrono::Utc::now();
    let approved_by = match authenticated_user_id_from_headers(&headers) {
        Ok(id) => id,
        Err(e) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<Approval>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            );
        }
    };
    let approver_role = match authenticated_user_role_from_headers(&headers) {
        Ok(role) => role,
        Err(e) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<Approval>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            );
        }
    };

    let approval = match sqlx::query_as!(
        Approval,
        r#"
        SELECT
            id,
            decision_id,
            identity_id,
            action,
            required_role,
            status as "status!: ApprovalStatus",
            approved_by as "approved_by?: Uuid",
            approved_at as "approved_at?: DateTime<Utc>",
            rejection_reason,
            expires_at as "expires_at!: DateTime<Utc>",
            created_at as "created_at!: DateTime<Utc>"
        FROM approvals
        WHERE id = $1
        "#,
        id
    )
    .fetch_optional(&state.db)
    .await
    {
        Ok(Some(record)) => record,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(ApiResponse::<Approval>::error(
                    GuardRailError::ApprovalNotFound(id.to_string()).error_code(),
                    GuardRailError::ApprovalNotFound(id.to_string()).to_string(),
                )),
            )
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::<Approval>::error("DB_ERROR", e.to_string())),
            )
        }
    };

    if approval.status != ApprovalStatus::Pending {
        let err = GuardRailError::ApprovalAlreadyProcessed;
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::<Approval>::error(
                err.error_code(),
                err.to_string(),
            )),
        );
    }

    if !can_process_approval(&approver_role, &approval.required_role) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiResponse::<Approval>::error(
                "FORBIDDEN",
                format!(
                    "Role '{}' cannot process approvals requiring '{}'",
                    approver_role, approval.required_role
                ),
            )),
        );
    }

    if approval.expires_at < now {
        let err = GuardRailError::ApprovalExpired;
        return (
            StatusCode::GONE,
            Json(ApiResponse::<Approval>::error(
                err.error_code(),
                err.to_string(),
            )),
        );
    }

    let updated = match sqlx::query_as!(
        Approval,
        r#"
        UPDATE approvals
        SET status = 'APPROVED',
            approved_by = $2,
            approved_at = $3,
            rejection_reason = NULL
        WHERE id = $1
        RETURNING
            id,
            decision_id,
            identity_id,
            action,
            required_role,
            status as "status!: ApprovalStatus",
            approved_by as "approved_by?: Uuid",
            approved_at as "approved_at?: DateTime<Utc>",
            rejection_reason,
            expires_at as "expires_at!: DateTime<Utc>",
            created_at as "created_at!: DateTime<Utc>"
        "#,
        id,
        approved_by,
        now,
    )
    .fetch_one(&state.db)
    .await
    {
        Ok(record) => record,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::<Approval>::error("DB_ERROR", e.to_string())),
            )
        }
    };

    (StatusCode::OK, Json(ApiResponse::success(updated)))
}

async fn reject_approval(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(req): Json<RejectRequest>,
) -> impl IntoResponse {
    let now = chrono::Utc::now();
    let approved_by = match authenticated_user_id_from_headers(&headers) {
        Ok(id) => id,
        Err(e) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<Approval>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            );
        }
    };
    let approver_role = match authenticated_user_role_from_headers(&headers) {
        Ok(role) => role,
        Err(e) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<Approval>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            );
        }
    };

    if req.reason.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::<Approval>::error(
                "INVALID_REASON",
                "Rejection reason is required",
            )),
        );
    }

    let approval = match sqlx::query_as!(
        Approval,
        r#"
        SELECT
            id,
            decision_id,
            identity_id,
            action,
            required_role,
            status as "status!: ApprovalStatus",
            approved_by as "approved_by?: Uuid",
            approved_at as "approved_at?: DateTime<Utc>",
            rejection_reason,
            expires_at as "expires_at!: DateTime<Utc>",
            created_at as "created_at!: DateTime<Utc>"
        FROM approvals
        WHERE id = $1
        "#,
        id
    )
    .fetch_optional(&state.db)
    .await
    {
        Ok(Some(record)) => record,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(ApiResponse::<Approval>::error(
                    GuardRailError::ApprovalNotFound(id.to_string()).error_code(),
                    GuardRailError::ApprovalNotFound(id.to_string()).to_string(),
                )),
            )
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::<Approval>::error("DB_ERROR", e.to_string())),
            )
        }
    };

    if approval.status != ApprovalStatus::Pending {
        let err = GuardRailError::ApprovalAlreadyProcessed;
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::<Approval>::error(
                err.error_code(),
                err.to_string(),
            )),
        );
    }

    if !can_process_approval(&approver_role, &approval.required_role) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiResponse::<Approval>::error(
                "FORBIDDEN",
                format!(
                    "Role '{}' cannot process approvals requiring '{}'",
                    approver_role, approval.required_role
                ),
            )),
        );
    }

    if approval.expires_at < now {
        let err = GuardRailError::ApprovalExpired;
        return (
            StatusCode::GONE,
            Json(ApiResponse::<Approval>::error(
                err.error_code(),
                err.to_string(),
            )),
        );
    }

    let updated = match sqlx::query_as!(
        Approval,
        r#"
        UPDATE approvals
        SET status = 'REJECTED',
            approved_by = $2,
            approved_at = $3,
            rejection_reason = $4
        WHERE id = $1
        RETURNING
            id,
            decision_id,
            identity_id,
            action,
            required_role,
            status as "status!: ApprovalStatus",
            approved_by as "approved_by?: Uuid",
            approved_at as "approved_at?: DateTime<Utc>",
            rejection_reason,
            expires_at as "expires_at!: DateTime<Utc>",
            created_at as "created_at!: DateTime<Utc>"
        "#,
        id,
        approved_by,
        now,
        req.reason,
    )
    .fetch_one(&state.db)
    .await
    {
        Ok(record) => record,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::<Approval>::error("DB_ERROR", e.to_string())),
            )
        }
    };

    (StatusCode::OK, Json(ApiResponse::success(updated)))
}

async fn simulate_policy(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<SimulateRequest>,
) -> impl IntoResponse {
    match simulate_policy_impl(&state, id, req).await {
        Ok(result) => (StatusCode::OK, Json(ApiResponse::success(result))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<PolicyEvalResult>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn simulate_policy_impl(
    state: &AppState,
    policy_id: Uuid,
    req: SimulateRequest,
) -> Result<PolicyEvalResult> {
    // Get the policy
    let policy = get_policy_impl(&state.db, policy_id).await?;

    // Create a fresh engine with just this policy
    let mut engine = PolicyEngine::new();
    engine.load_policy(policy.id, &policy.name, &policy.rego_source)?;

    let normalized_identity = normalize_identity_for_policy(req.identity)?;

    // Build input
    let input = serde_json::json!({
        "identity": normalized_identity,
        "action": req.action,
        "context": req.context,
    });

    // Evaluate
    let result = engine.evaluate(&input)?;

    Ok(result)
}

async fn simulate_agents(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<SimulateAgentsRequest>,
) -> impl IntoResponse {
    match simulate_agents_impl(&state, id, req).await {
        Ok(result) => (StatusCode::OK, Json(ApiResponse::success(result))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<SimulateAgentsResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn simulate_agents_impl(
    state: &AppState,
    policy_id: Uuid,
    req: SimulateAgentsRequest,
) -> Result<SimulateAgentsResponse> {
    if req.agents.is_empty() {
        return Err(GuardRailError::InvalidInput(
            "agents must contain at least one simulation agent".to_string(),
        ));
    }

    let steps_per_agent = req.steps_per_agent.unwrap_or(5).clamp(1, 50);
    let freeze_threshold = req.freeze_deny_threshold.unwrap_or(0.25).clamp(0.0, 1.0);
    let policy = get_policy_impl(&state.db, policy_id).await?;

    let solana_rpc_url = req
        .solana_rpc_url
        .or_else(|| std::env::var("SOLANA_RPC_URL").ok());
    let solana_slot = if let Some(url) = solana_rpc_url {
        fetch_solana_slot(&state.http_client, &url).await
    } else {
        None
    };

    let mut agent_runs = Vec::with_capacity(req.agents.len());
    let mut total_allow = 0u32;
    let mut total_require_approval = 0u32;
    let mut total_deny = 0u32;

    for agent in req.agents {
        let mut engine = PolicyEngine::new();
        engine.load_policy(policy.id, &policy.name, &policy.rego_source)?;

        let identity = normalize_identity_for_policy(agent.identity.clone())?;
        let mut actions = Vec::with_capacity(steps_per_agent as usize);
        let mut allow_count = 0u32;
        let mut require_approval_count = 0u32;
        let mut deny_count = 0u32;

        for step in 0..steps_per_agent {
            let (action, context) = build_agent_action(&agent, step, solana_slot);
            let input = serde_json::json!({
                "identity": identity.clone(),
                "action": action.clone(),
                "context": context,
            });

            let result = engine.evaluate(&input)?;

            match result.decision {
                Decision::Allow => allow_count += 1,
                Decision::RequireApproval => require_approval_count += 1,
                Decision::Deny => deny_count += 1,
            }

            actions.push(AgentActionDecision {
                step,
                action_type: action.action_type,
                amount: action.amount.clone(),
                target_address: action.target_address.clone(),
                decision: result.decision,
                reasons: result.reasons,
                required_approvers: result.required_approvers,
            });
        }

        total_allow += allow_count;
        total_require_approval += require_approval_count;
        total_deny += deny_count;

        agent_runs.push(AgentRunSummary {
            label: agent.label,
            behavior: agent.behavior,
            allow_count,
            require_approval_count,
            deny_count,
            actions,
        });
    }

    let total_actions = total_allow + total_require_approval + total_deny;
    let deny_ratio = if total_actions == 0 {
        0.0
    } else {
        total_deny as f64 / total_actions as f64
    };

    Ok(SimulateAgentsResponse {
        policy_id,
        evaluated_at: Utc::now(),
        solana_slot,
        total_actions,
        allow_count: total_allow,
        require_approval_count: total_require_approval,
        deny_count: total_deny,
        freeze_recommended: deny_ratio >= freeze_threshold,
        agent_runs,
    })
}

fn normalize_identity_for_policy(identity: serde_json::Value) -> Result<serde_json::Value> {
    let mut map = identity
        .as_object()
        .cloned()
        .ok_or_else(|| GuardRailError::InvalidInput("identity must be an object".to_string()))?;

    match (map.get("type").cloned(), map.get("identity_type").cloned()) {
        (Some(t), None) => {
            map.insert("identity_type".to_string(), t);
        }
        (None, Some(t)) => {
            map.insert("type".to_string(), t);
        }
        _ => {}
    }

    map.entry("metadata".to_string())
        .or_insert_with(|| serde_json::json!({}));
    map.entry("credentials".to_string())
        .or_insert_with(|| serde_json::json!([]));

    Ok(serde_json::Value::Object(map))
}

fn build_agent_action(
    agent: &AgentSpec,
    step: u32,
    solana_slot: Option<u64>,
) -> (Action, ActionContext) {
    let base_amount = agent.base_amount.unwrap_or(25_000.0);
    let stepped_amount = base_amount + (step as f64 * (base_amount * 0.10));
    let amount = format!("{:.0}", stepped_amount);
    let asset = agent.asset.clone().unwrap_or_else(|| "USDC".to_string());
    let target_address = agent.target_addresses.as_ref().and_then(|addresses| {
        if addresses.is_empty() {
            None
        } else {
            Some(addresses[(step as usize) % addresses.len()].clone())
        }
    });

    let (action_type, metadata) = match &agent.behavior {
        AgentBehavior::FlashLoanArbitrage => (
            ActionType::Swap,
            serde_json::json!({
                "strategy": "flash_loan_arb",
                "flash_loan_detected": true,
                "hop_count": 3 + (step % 3),
                "loan_cycles": 1 + (step % 2),
                "slippage_bps": 40 + (step * 5),
            }),
        ),
        AgentBehavior::RwaCustodySweep => (
            ActionType::Transfer,
            serde_json::json!({
                "strategy": "rwa_custody_sweep",
                "custody_flow": "omnibus_to_subcustody",
                "beneficiary_change": step.is_multiple_of(3),
                "jurisdiction": "US",
            }),
        ),
        AgentBehavior::MarketMaking => (
            ActionType::Trade,
            serde_json::json!({
                "strategy": "market_making",
                "inventory_skew": ((step as i32 % 5) - 2) * 10,
                "volatility_regime": if step.is_multiple_of(4) { "HIGH" } else { "NORMAL" },
            }),
        ),
    };

    let action = Action {
        action_type,
        amount: Some(amount),
        asset: Some(asset),
        source_address: None,
        target_address,
        metadata,
    };

    let context = ActionContext {
        ip_address: None,
        device_id: None,
        user_agent: Some("guardrail-sim-agent/1.0".to_string()),
        geo_location: None,
        timestamp: Utc::now(),
        session_id: Some(format!("sim-step-{}", step)),
        metadata: serde_json::json!({
            "simulation": true,
            "solana_slot": solana_slot,
            "behavior": agent.behavior.clone(),
            "agent_label": agent.label.clone(),
        }),
    };

    (action, context)
}

async fn fetch_solana_slot(client: &reqwest::Client, rpc_url: &str) -> Option<u64> {
    let payload = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getSlot",
        "params": [{
            "commitment": "processed"
        }],
    });

    let response = client.post(rpc_url).json(&payload).send().await.ok()?;
    let body: serde_json::Value = response.json().await.ok()?;
    body.get("result").and_then(|value| value.as_u64())
}

async fn record_policy_decision_event(
    state: &AppState,
    actor_id: Uuid,
    decision_id: Uuid,
    payload: serde_json::Value,
) -> Result<()> {
    let event_path = "/api/v1/events";
    let endpoint = format!(
        "{}{}",
        state.movement_ledger_url.trim_end_matches('/'),
        event_path
    );
    let body = serde_json::to_string(&serde_json::json!({
        "event_type": EventType::PolicyDecision,
        "actor_id": actor_id,
        "policy_decision_id": decision_id,
        "payload": payload,
    }))?;
    let timestamp = Utc::now().timestamp();
    let signature = guardrail_shared::sign_service_request(
        &state.service_auth_secret,
        Method::POST.as_str(),
        event_path,
        None,
        timestamp,
        &body,
    );

    let response = state
        .http_client
        .post(endpoint)
        .header(header::CONTENT_TYPE, "application/json")
        .header(SERVICE_TIMESTAMP_HEADER, timestamp.to_string())
        .header(SERVICE_SIGNATURE_HEADER, signature)
        .body(body)
        .send()
        .await
        .map_err(|e| {
            GuardRailError::ExternalService(format!("movement-ledger request failed: {}", e))
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let text = response
            .text()
            .await
            .unwrap_or_else(|_| "<unreadable response body>".to_string());
        return Err(GuardRailError::ExternalService(format!(
            "movement-ledger rejected event (status {}): {}",
            status, text
        )));
    }

    Ok(())
}

async fn activate_policy(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match activate_policy_impl(&state, id, true).await {
        Ok(policy) => (StatusCode::OK, Json(ApiResponse::success(policy))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Policy>::error(e.error_code(), e.to_string())),
            )
        }
    }
}

async fn deactivate_policy(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match activate_policy_impl(&state, id, false).await {
        Ok(policy) => (StatusCode::OK, Json(ApiResponse::success(policy))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<Policy>::error(e.error_code(), e.to_string())),
            )
        }
    }
}

async fn activate_policy_impl(state: &AppState, id: Uuid, active: bool) -> Result<Policy> {
    let now = chrono::Utc::now();

    let policy = sqlx::query_as!(
        Policy,
        r#"
        UPDATE policies
        SET is_active = $2, updated_at = $3
        WHERE id = $1
        RETURNING id,
                  name,
                  description,
                  version,
                  rego_source,
                  is_active as "is_active!: bool",
                  created_by as "created_by?: Uuid",
                  created_at as "created_at!: DateTime<Utc>",
                  updated_at as "updated_at!: DateTime<Utc>"
        "#,
        id,
        active,
        now,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| GuardRailError::PolicyNotFound(id.to_string()))?;

    // Reload policies in engine
    reload_policies(state).await?;

    Ok(policy)
}

async fn reload_policies(state: &AppState) -> Result<()> {
    let policies = sqlx::query!(
        r#"
        SELECT id, name, rego_source
        FROM policies
        WHERE is_active = true
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    let mut engine = state.engine.write().await;
    engine.clear();

    for policy in policies {
        if let Err(e) = engine.load_policy(policy.id, &policy.name, &policy.rego_source) {
            tracing::error!("Failed to load policy {}: {}", policy.name, e);
        }
    }

    Ok(())
}

// ============================================================================
// Router
// ============================================================================

fn create_router(state: Arc<AppState>, cors_allowed_origins: Vec<header::HeaderValue>) -> Router {
    let auth_state = state.clone();
    Router::new()
        // Health check
        .route("/health", get(health)) // auth
        .route("/health/ready", get(health)) // auth
        .route("/health/live", get(live)) // auth
        // Policy CRUD
        .route("/api/v1/policies", post(create_policy))
        .route("/api/v1/policies", get(list_policies)) // auth
        .route("/api/v1/policies/{id}", get(get_policy)) // auth
        .route("/api/v1/policies/{id}/activate", post(activate_policy))
        .route("/api/v1/policies/{id}/deactivate", post(deactivate_policy))
        .route("/api/v1/policies/{id}/simulate", post(simulate_policy))
        .route(
            "/api/v1/policies/{id}/simulate-agents",
            post(simulate_agents),
        )
        // Approvals
        .route("/api/v1/approvals", get(list_approvals)) // auth
        .route("/api/v1/approvals/{id}/approve", post(approve_approval))
        .route("/api/v1/approvals/{id}/reject", post(reject_approval))
        // Action checking
        .route("/api/v1/check", post(check_action))
        .with_state(state)
        .layer(middleware::from_fn_with_state(
            auth_state,
            internal_service_auth_middleware,
        ))
        .layer(
            CorsLayer::new()
                .allow_origin(cors_allowed_origins)
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::PATCH,
                    Method::DELETE,
                ])
                .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
                .expose_headers([header::CONTENT_TYPE]),
        )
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
                    .unwrap_or_else(|_| "policy_engine=debug,tower_http=debug".into()),
            )
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "policy_engine=debug,tower_http=debug".into()),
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

    // Create policy engine; load WASM if POLICY_WASM_PATH is set (wasm-policies feature)
    let policy_engine = match std::env::var("POLICY_WASM_PATH") {
        Ok(path) => match std::fs::read(&path) {
            Ok(wasm_bytes) => match PolicyEngine::new().with_wasm(wasm_bytes) {
                Ok(eng) => {
                    tracing::info!("Loaded WASM policy module from {}", path);
                    eng
                }
                Err(e) => {
                    tracing::warn!("Failed to load WASM: {} (using regorus)", e);
                    PolicyEngine::new()
                }
            },
            Err(e) => {
                tracing::warn!("Failed to read WASM at {}: {} (using regorus)", path, e);
                PolicyEngine::new()
            }
        },
        Err(_) => PolicyEngine::new(),
    };
    let engine = Arc::new(RwLock::new(policy_engine));
    let movement_ledger_url = std::env::var("MOVEMENT_LEDGER_URL")
        .unwrap_or_else(|_| "http://localhost:3003".to_string());
    let redis_client =
        std::env::var("REDIS_URL")
            .ok()
            .and_then(|url| match redis::Client::open(url) {
                Ok(client) => Some(client),
                Err(e) => {
                    tracing::warn!(
                        "Failed to initialize Redis client for idempotency cache: {}",
                        e
                    );
                    None
                }
            });
    let http_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;

    // Create app state
    let state = Arc::new(AppState {
        db: db.clone(),
        engine,
        http_client,
        redis_client,
        movement_ledger_url,
        service_auth_secret,
        signature_max_skew_secs,
    });

    // Load active policies
    reload_policies(&state).await?;
    tracing::info!("Loaded active policies");

    // Configure CORS allowlist
    let cors_allowed_origins = std::env::var("CORS_ALLOWED_ORIGINS")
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
        });

    // Create router
    let app = create_router(state, cors_allowed_origins);

    // Start server
    let port = std::env::var("PORT").unwrap_or_else(|_| "3002".to_string());
    let bind_host = std::env::var("BIND_HOST")
        .or_else(|_| std::env::var("SERVICE_BIND_HOST"))
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    let addr = format!("{}:{}", bind_host, port);

    tracing::info!("Policy Engine listening on {}", addr);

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
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn test_default_allow() {
        let engine = PolicyEngine::new();
        let input = json!({
            "identity": { "id": "123", "type": "USER" },
            "action": { "action_type": "TRANSFER", "amount": 100 },
        });

        let result = engine.evaluate(&input).unwrap();
        assert_eq!(result.decision, Decision::Allow);
        assert!(result.reasons.is_empty());
        assert!(result.required_approvers.is_empty());
    }

    #[test]
    fn test_malformed_rego() {
        let mut engine = PolicyEngine::new();
        let result = engine.load_policy(Uuid::new_v4(), "test_malformed", "this is not valid rego rules!");
        assert!(result.is_err());
        match result.unwrap_err() {
            GuardRailError::PolicyEvaluation(_) => {}
            e => panic!("Expected PolicyEvaluation error, got {:?}", e),
        }
    }

    #[test]
    fn test_decision_deny() {
        let mut engine = PolicyEngine::new();
        let policy = r#"
        package guardrail
        deny["Amount too high"] if {
            input.action.amount > 1000
        }
        "#;
        engine.load_policy(Uuid::new_v4(), "test-deny", policy).unwrap();

        let input = json!({
            "action": { "amount": 2000 },
        });

        let result = engine.evaluate(&input).unwrap();
        assert_eq!(result.decision, Decision::Deny);
        assert_eq!(result.reasons, vec!["Amount too high"]);
    }

    #[test]
    fn test_decision_require_approval() {
        let mut engine = PolicyEngine::new();
        let policy = r#"
        package guardrail
        require_approval["risk_officer"] if {
            input.action.amount > 500
        }
        "#;
        engine.load_policy(Uuid::new_v4(), "test-approve", policy).unwrap();

        let input = json!({
            "action": { "amount": 800 },
        });

        let result = engine.evaluate(&input).unwrap();
        assert_eq!(result.decision, Decision::RequireApproval);
        assert_eq!(result.required_approvers, vec!["risk_officer"]);
    }

    #[test]
    fn test_decision_allow() {
        let mut engine = PolicyEngine::new();
        // A policy that could explicitly allow or implicit allow when no match
        let policy = r#"
        package guardrail
        deny["Too high"] if {
            input.action.amount > 1000
        }
        "#;
        engine.load_policy(Uuid::new_v4(), "test-allow", policy).unwrap();

        let input = json!({
            "action": { "amount": 200 },
        });

        let result = engine.evaluate(&input).unwrap();
        assert_eq!(result.decision, Decision::Allow);
        assert!(result.reasons.is_empty());
    }
}

#[cfg(test)]
pub mod integration_tests;

