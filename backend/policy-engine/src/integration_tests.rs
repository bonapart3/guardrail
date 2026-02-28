#[cfg(test)]
mod tests {
    use crate::{create_router, AppState, PolicyEngine};
    use axum::{
        body::Body,
        http::{self, Request, StatusCode},
    };
    use chrono::Utc;
    use guardrail_shared::{
        Action, ActionContext, ActionType, CheckActionRequest, Decision, PolicyDecision,
    };
    use serde_json::json;
    use sqlx::postgres::PgPoolOptions;
    use std::sync::Arc;
    use testcontainers::{runners::AsyncRunner, ImageExt};
    use testcontainers_modules::{postgres::Postgres, redis::Redis};
    use tokio::sync::RwLock;
    use tower::ServiceExt;
    use uuid::Uuid;

    #[tokio::test]
    #[ignore = "Requires local Docker daemon for Testcontainers"]
    async fn test_full_check_action_integration() {
        // Start Postgres
        let pg_container = Postgres::default()
            .with_tag("15-alpine")
            .start()
            .await
            .expect("Failed to start Postgres");
        let pg_host = pg_container.get_host().await.unwrap();
        let pg_port = pg_container.get_host_port_ipv4(5432).await.unwrap();
        let database_url = format!("postgres://postgres:postgres@{}:{}/postgres", pg_host, pg_port);

        // Start Redis
        let redis_container = Redis::default()
            .with_tag("7-alpine")
            .start()
            .await
            .expect("Failed to start Redis");
        let redis_host = redis_container.get_host().await.unwrap();
        let redis_port = redis_container.get_host_port_ipv4(6379).await.unwrap();
        let redis_url = format!("redis://{}:{}", redis_host, redis_port);

        // Setup DB
        let db = PgPoolOptions::new()
            .max_connections(5)
            .connect(&database_url)
            .await
            .expect("Failed to connect to Postgres");
        
        sqlx::migrate!("../../supabase/migrations")
            .run(&db)
            .await
            .expect("Failed to run migrations");

        // Prepare dummy identity
        let identity_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO identities (id, identity_type, display_name, metadata, is_active, created_at, updated_at)
            VALUES ($1, 'AGENT', 'Test Agent', '{}', true, $2, $2)
            "#
        )
        .bind(identity_id)
        .bind(Utc::now())
        .execute(&db)
        .await
        .expect("Failed to insert identity");

        // Insert credentials
        sqlx::query(
            r#"
            INSERT INTO credentials (id, identity_id, credential_type, provider, value, created_at, updated_at)
            VALUES ($1, $2, 'KYC_LEVEL', 'TestProvider', '"Tier1"', $3, $3)
            "#
        )
        .bind(Uuid::new_v4())
        .bind(identity_id)
        .bind(Utc::now())
        .execute(&db)
        .await
        .expect("Failed to insert credential");

        // Setup policy
        let mut policy_engine = PolicyEngine::new();
        let policy_source = r#"
        package guardrail
        require_approval["super_admin"] if {
            to_number(input.action.amount) > 500
        }
        deny["Missing basic KYC"] if {
            to_number(input.action.amount) > 100
            not has_kyc(input.identity.credentials, "Tier2")
        }
        
        has_kyc(credentials, required_level) if {
            some c in credentials
            c.credential_type == "KYC_LEVEL"
            c.value == required_level
        }
        "#;
        
        let policy_id = Uuid::new_v4();
        policy_engine.load_policy(policy_id, "Test Integration Policy", policy_source).unwrap();
        
        sqlx::query(
            r#"
            INSERT INTO policies (id, name, description, version, rego_source, is_active, created_at, updated_at)
            VALUES ($1, 'Test Integration Policy', '', '1.0.0', $2, true, $3, $3)
            "#
        )
        .bind(policy_id)
        .bind(policy_source)
        .bind(Utc::now())
        .execute(&db)
        .await
        .expect("Failed to insert policy");

        let engine = Arc::new(RwLock::new(policy_engine));
        let redis_client = redis::Client::open(redis_url.clone()).ok();

        let state = Arc::new(AppState {
            db: db.clone(),
            engine,
            http_client: reqwest::Client::new(),
            redis_client,
            movement_ledger_url: "http://localhost:3003".to_string(), // mocked
            service_auth_secret: "test_secret_for_integration_testing_only".to_string(),
            signature_max_skew_secs: 300,
        });

        let app = create_router(state.clone(), vec![]);

        // 1. Check with low amount, but missing KYC -> Deny
        let deny_action = Action {
            action_type: ActionType::Transfer,
            target_address: Some("0x123".to_string()),
            source_address: None,
            amount: Some("500".to_string()),
            asset: None,
            metadata: json!({}),
        };
        let context = ActionContext {
            ip_address: None,
            device_id: None,
            user_agent: None,
            geo_location: None,
            timestamp: Utc::now(),
            session_id: None,
            metadata: json!({}),
        };

        let req_deny = CheckActionRequest {
            identity_id,
            action: deny_action.clone(),
            context: context.clone(),
        };

        // Create an internal signed request (using the mocked logic if applicable, wait, the /check endpoint relies on internal_service_auth_middleware)
        // Let's generate a valid signature!
        let now = Utc::now().timestamp();
        let payload = serde_json::to_string(&req_deny).unwrap();
        
        let auth_signature = guardrail_shared::crypto::sign_service_request_with_context(
            "test_secret_for_integration_testing_only",
            "POST",
            "/api/v1/check",
            None,
            now,
            &payload,
            Some(""),
        );

        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/check")
            .header(http::header::CONTENT_TYPE, "application/json")
            .header(guardrail_shared::SERVICE_TIMESTAMP_HEADER, now.to_string())
            .header(guardrail_shared::SERVICE_SIGNATURE_HEADER, auth_signature)
            // Idempotency key
            .header("idempotency-key", "test-key-1")
            .body(Body::from(payload))
            .unwrap();

        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        
        let body_bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let resp_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
        
        let success = resp_json["success"].as_bool().unwrap();
        assert!(success);
        let decision: PolicyDecision = serde_json::from_value(resp_json["data"].clone()).unwrap();
        assert_eq!(decision.decision, Decision::Deny);
        assert_eq!(decision.reasons, vec!["Missing basic KYC"]);

        // Update Identity to have Tier2 (which will bypass Deny but trigger RequireApproval if amount > 500)
        sqlx::query(
            r#"
            UPDATE credentials SET value = '"Tier2"' WHERE identity_id = $1
            "#,
        )
        .bind(identity_id)
        .execute(&db)
        .await
        .unwrap();

        let req_approve = CheckActionRequest {
            identity_id,
            action: Action { amount: Some("600".to_string()), ..deny_action },
            context,
        };

        let payload2 = serde_json::to_string(&req_approve).unwrap();
        let now2 = Utc::now().timestamp();
        let auth_signature2 = guardrail_shared::crypto::sign_service_request_with_context(
            "test_secret_for_integration_testing_only",
            "POST",
            "/api/v1/check",
            None,
            now2,
            &payload2,
            Some(""),
        );

        let request2 = Request::builder()
            .method("POST")
            .uri("/api/v1/check")
            .header(http::header::CONTENT_TYPE, "application/json")
            .header(guardrail_shared::SERVICE_TIMESTAMP_HEADER, now2.to_string())
            .header(guardrail_shared::SERVICE_SIGNATURE_HEADER, auth_signature2)
            .header("idempotency-key", "test-key-2")
            .body(Body::from(payload2.clone()))
            .unwrap();

        let response2 = app.clone().oneshot(request2).await.unwrap();
        assert_eq!(response2.status(), StatusCode::OK);
        
        let body_bytes2 = axum::body::to_bytes(response2.into_body(), usize::MAX).await.unwrap();
        let resp_json2: serde_json::Value = serde_json::from_slice(&body_bytes2).unwrap();
        
        assert!(resp_json2["success"].as_bool().unwrap());
        let decision2: PolicyDecision = serde_json::from_value(resp_json2["data"].clone()).unwrap();
        assert_eq!(decision2.decision, Decision::RequireApproval);
        assert_eq!(decision2.required_approvers, vec!["super_admin"]);

        // Now test Idempotency! The second request to test-key-2 with same payload should return RequireApproval immediately 
        // without writing to DB, leveraging Redis / Postgres cache.
        let now3 = Utc::now().timestamp();
        let auth_signature3 = guardrail_shared::crypto::sign_service_request_with_context(
            "test_secret_for_integration_testing_only",
            "POST",
            "/api/v1/check",
            None,
            now3,
            &payload2,
            Some(""),
        );

        let request3 = Request::builder()
            .method("POST")
            .uri("/api/v1/check")
            .header(http::header::CONTENT_TYPE, "application/json")
            .header(guardrail_shared::SERVICE_TIMESTAMP_HEADER, now3.to_string())
            .header(guardrail_shared::SERVICE_SIGNATURE_HEADER, auth_signature3)
            .header("idempotency-key", "test-key-2")
            .body(Body::from(payload2.clone()))
            .unwrap();

        let response3 = app.clone().oneshot(request3).await.unwrap();
        assert_eq!(response3.status(), StatusCode::OK);
        let body_bytes3 = axum::body::to_bytes(response3.into_body(), usize::MAX).await.unwrap();
        let resp_json3: serde_json::Value = serde_json::from_slice(&body_bytes3).unwrap();
        let decision3: PolicyDecision = serde_json::from_value(resp_json3["data"].clone()).unwrap();
        assert_eq!(decision3.decision_id, decision2.decision_id); // Cached response id matches!
    }
}
