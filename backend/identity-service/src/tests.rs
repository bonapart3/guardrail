use super::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use guardrail_shared::{CreateIdentityRequest, Identity, IdentityType};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt; // for `oneshot` and `ready`
use uuid::Uuid;

async fn setup_test_db() -> PgPool {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/guardrail".to_string());
    
    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to connect to database in tests");
    
    // Attempt migrations, though the user might have already run them
    let _ = sqlx::migrate!("../../supabase/migrations").run(&db).await;
    
    db
}

fn create_test_state(db: PgPool) -> Arc<AppState> {
    Arc::new(AppState {
        db,
        service_auth_secret: DEV_SERVICE_AUTH_SECRET_FALLBACK.to_string(),
        signature_max_skew_secs: 300,
    })
}

fn create_auth_headers(method: &str, path: &str, body: &str, query: Option<&str>, state: &AppState) -> (String, String) {
    let timestamp = Utc::now().timestamp();
    let actor_context = "";
    
    let signature = guardrail_shared::sign_service_request_with_context(
        &state.service_auth_secret,
        method,
        path,
        query,
        timestamp,
        body,
        Some(actor_context),
    );
    
    (timestamp.to_string(), signature)
}

#[tokio::test]
async fn test_health_endpoints() {
    let db = setup_test_db().await;
    let state = create_test_state(db);
    let app = create_router(state);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_create_and_get_identity() {
    let db = setup_test_db().await;
    let state = create_test_state(db);
    let app = create_router(state.clone());

    let req_body = CreateIdentityRequest {
        identity_type: IdentityType::Human,
        external_id: Some(format!("test-user-{}", Uuid::new_v4())),
        display_name: "Test User".to_string(),
        metadata: Some(json!({"role": "tester"})),
        organization_id: None,
    };
    
    let body_json = serde_json::to_string(&req_body).unwrap();
    let (ts, sig) = create_auth_headers("POST", "/api/v1/identities", &body_json, None, &state);

    let response = app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/identities")
                .header(axum::http::header::CONTENT_TYPE, "application/json")
                .header(SERVICE_TIMESTAMP_HEADER, ts.clone())
                .header(SERVICE_SIGNATURE_HEADER, sig.clone())
                .body(Body::from(body_json))
                .unwrap(),
        )
        .await
        .unwrap();

    let status = response.status();
    let body_bytes = axum::body::to_bytes(response.into_body(), 10 * 1024 * 1024).await.unwrap();
    if status != StatusCode::CREATED {
        let body_text = String::from_utf8_lossy(&body_bytes);
        println!("Error creating identity: Status {}, Body: {}", status, body_text);
    }
    assert_eq!(status, StatusCode::CREATED);
    
    let api_resp: guardrail_shared::ApiResponse<Identity> = serde_json::from_slice(&body_bytes).unwrap();
    let identity = api_resp.data.unwrap();
    
    assert_eq!(identity.display_name, "Test User");
    
    // Now GET it
    let path = format!("/api/v1/identities/{}", identity.id);
    let (ts2, sig2) = create_auth_headers("GET", &path, "", None, &state);

    let get_response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(&path)
                .header(SERVICE_TIMESTAMP_HEADER, ts2)
                .header(SERVICE_SIGNATURE_HEADER, sig2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(get_response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_unauthorized_request_rejected() {
    let db = setup_test_db().await;
    let state = create_test_state(db);
    let app = create_router(state);

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/identities")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // No headers means unauthorized
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
