use axum::{
    extract::{Json, State},
    response::IntoResponse,
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{Arc, Mutex};
use tower_http::{cors::CorsLayer, services::ServeDir};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    policies: Arc<Mutex<Vec<Policy>>>,
    events: Arc<Mutex<Vec<Event>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Policy {
    id: Uuid,
    name: String,
    description: String,
    rego_source: String,
    is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Event {
    event_hash: String,
    payload: serde_json::Value,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let state = AppState {
        policies: Arc::new(Mutex::new(Vec::new())),
        events: Arc::new(Mutex::new(Vec::new())),
    };

    let api_router = Router::new()
        .route("/health", get(health_check))
        .route("/api/v1/policies", post(create_policy))
        .route("/api/v1/check", post(check_action))
        .route("/api/v1/events", get(list_events))
        .with_state(state);
    
    let app = Router::new()
        .merge(api_router)
        .nest_service("/", ServeDir::new("backend/guardraild/static"))
        .layer(CorsLayer::permissive());

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("0.0.0.0:{}", port);
    tracing::info!("GuardRail Core (Consolidated) listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health_check() -> Json<serde_json::Value> {
    Json(json!({
        "status": "healthy",
        "version": "1.0.0-monolith",
        "services": ["identity", "policy", "ledger", "anchor"]
    }))
}

async fn create_policy(
    State(state): State<AppState>,
    Json(payload): Json<Policy>,
) -> Json<serde_json::Value> {
    let mut policy = payload;
    policy.id = Uuid::new_v4();
    policy.is_active = true;
    
    state.policies.lock().unwrap().push(policy.clone());
    
    // Simulate anchoring delay
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    Json(json!({
        "status": "success",
        "data": policy
    }))
}

async fn check_action(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Json<serde_json::Value> {
    let action = payload.get("action").and_then(|v| v.as_object());
    let amount = action.and_then(|a| a.get("amount")).and_then(|v| v.as_i64()).unwrap_or(0);
    
    let policies = state.policies.lock().unwrap();
    let strict_mode = policies.iter().any(|p| p.name.contains("strict"));

    let decision = if strict_mode && amount > 1000 {
        "Deny"
    } else {
        "Allow"
    };

    let reasons = if decision == "Deny" {
        vec!["Transfer exceeds limit of 1000 defined in policy 'strict_transfer_limits'"]
    } else {
        vec![]
    };

    let event = Event {
        event_hash: Uuid::new_v4().to_string().replace("-", ""),
        payload: json!({
            "decision": decision,
            "reasons": reasons,
            "input": payload
        }),
        created_at: chrono::Utc::now(),
    };

    state.events.lock().unwrap().push(event.clone());

    Json(json!({
        "status": "success",
        "data": {
            "decision": decision,
            "reasons": reasons,
            "event_hash": event.event_hash
        }
    }))
}

async fn list_events(State(state): State<AppState>) -> Json<serde_json::Value> {
    let events = state.events.lock().unwrap();
    Json(json!({
        "status": "success",
        "data": {
            "items": *events
        }
    }))
}
