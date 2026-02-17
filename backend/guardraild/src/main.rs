use axum::Router;
use axum::http::{header, Method};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::services::ServeDir;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "guardraild=debug,tower_http=debug,identity_service=info,policy_engine=info,movement_ledger=info,chain_anchor=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load environment variables
    dotenvy::dotenv().ok();

    // Database connection
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let db = PgPoolOptions::new()
        .max_connections(50)
        .connect(&database_url)
        .await?;

    tracing::info!("Connected to database");

    // ========================================================================
    // Identity Service
    // ========================================================================
    let identity_state = Arc::new(identity_service::AppState { db: db.clone() });
    let identity_router = identity_service::create_router(identity_state);

    // ========================================================================
    // Policy Engine
    // ========================================================================
    let policy_engine_core = match std::env::var("POLICY_WASM_PATH").and_then(|path| std::fs::read(&path).map(|b| (path, b))) {
        Ok((path, wasm_bytes)) => match policy_engine::PolicyEngine::new().with_wasm(wasm_bytes) {
            Ok(eng) => {
                tracing::info!("Loaded WASM policy module from {}", path);
                eng
            }
            Err(e) => {
                tracing::warn!("Failed to load WASM: {} (using regorus)", e);
                policy_engine::PolicyEngine::new()
            }
        },
        Err(_) => policy_engine::PolicyEngine::new(),
    };

    let engine = Arc::new(RwLock::new(policy_engine_core));
    let policy_state = Arc::new(policy_engine::AppState {
        db: db.clone(),
        engine: engine.clone(),
    });

    // Reload active policies from DB
    {
        let policies = sqlx::query!(
            r#"
            SELECT id, name, rego_source
            FROM policies
            WHERE is_active = true
            ORDER BY created_at ASC
            "#
        )
        .fetch_all(&db)
        .await?;

        let mut engine_write = engine.write().await;
        for policy in policies {
            if let Err(e) = engine_write.load_policy(policy.id, &policy.name, &policy.rego_source) {
                tracing::error!("Failed to load policy {}: {}", policy.name, e);
            }
        }
        tracing::info!("Loaded {} policies", engine_write.loaded_policies.len());
    }

    let policy_router = policy_engine::create_router(policy_state);

    // ========================================================================
    // Movement Ledger
    // ========================================================================
    let last_event = sqlx::query!(
        r#"
        SELECT sequence_number, event_hash
        FROM movement_events
        ORDER BY sequence_number DESC
        LIMIT 1
        "#
    )
    .fetch_optional(&db)
    .await?
    .map(|row| movement_ledger::LastEventInfo {
        sequence_number: row.sequence_number,
        event_hash: row.event_hash,
    });

    tracing::info!(
        "Last event sequence: {:?}",
        last_event.as_ref().map(|e| e.sequence_number)
    );

    let ledger_state = Arc::new(movement_ledger::AppState {
        db: db.clone(),
        last_event: Arc::new(RwLock::new(last_event)),
    });
    let ledger_router = movement_ledger::create_router(ledger_state);

    // ========================================================================
    // Chain Anchor
    // ========================================================================
    let anchor_config = chain_anchor::AnchorConfig {
        batch_size: std::env::var("ANCHOR_BATCH_SIZE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1000),
        anchor_interval_secs: std::env::var("ANCHOR_INTERVAL_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3600),
        ethereum_enabled: std::env::var("ETHEREUM_ENABLED")
            .map(|s| s == "true")
            .unwrap_or(false),
        solana_enabled: std::env::var("SOLANA_ENABLED")
            .map(|s| s == "true")
            .unwrap_or(false),
        ethereum_rpc_url: std::env::var("ETHEREUM_RPC_URL").ok(),
        ethereum_contract_address: std::env::var("ETHEREUM_CONTRACT_ADDRESS").ok(),
        solana_rpc_url: std::env::var("SOLANA_RPC_URL").ok(),
        solana_program_id: std::env::var("SOLANA_PROGRAM_ID").ok(),
    };

    let anchor_state = Arc::new(chain_anchor::AppState {
        db: db.clone(),
        config: Arc::new(anchor_config),
        ethereum: Arc::new(RwLock::new(None)),
        solana: Arc::new(RwLock::new(None)),
    });

    // Start background anchor scheduler
    let scheduler_state = anchor_state.clone();
    tokio::spawn(async move {
        chain_anchor::run_scheduler(scheduler_state).await;
    });

    let anchor_router = chain_anchor::create_router(anchor_state);

    // ========================================================================
    // Health endpoint
    // ========================================================================
    let health_router = Router::new().route(
        "/api/v1/health",
        axum::routing::get(|| async {
            axum::Json(serde_json::json!({
                "status": "healthy",
                "service": "guardrail-orchestrator",
                "version": env!("CARGO_PKG_VERSION"),
                "timestamp": chrono::Utc::now().to_rfc3339()
            }))
        }),
    );

    // ========================================================================
    // Merge All Routers
    // ========================================================================
    // CORS: restrict to explicit origins (comma-separated CORS_ORIGINS env, default localhost)
    let cors = {
        let origins_str = std::env::var("CORS_ORIGINS")
            .unwrap_or_else(|_| format!("http://localhost:{}", std::env::var("PORT").unwrap_or_else(|_| "3005".into())));
        let origins: Vec<_> = origins_str
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::PATCH])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT])
    };

    let app = Router::new()
        .merge(health_router)
        .merge(identity_router)
        .merge(policy_router)
        .merge(ledger_router)
        .merge(anchor_router)
        .layer(cors)
        .fallback_service(ServeDir::new("backend/guardraild/static"));

    // Start server — bind to BIND_ADDR (default 127.0.0.1 for security)
    let port = std::env::var("PORT").unwrap_or_else(|_| "3005".to_string());
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1".to_string());
    let addr = format!("{}:{}", bind_addr, port);

    tracing::info!("🛡️  GuardRail Orchestrator listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
