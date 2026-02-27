//! Core domain types for GuardRail

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ============================================================================
// Identity Types
// ============================================================================

/// Type of identity in the system
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "identity_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IdentityType {
    Human,
    Agent,
    Organization,
}

/// An identity represents a user, agent, or organization in the system
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Identity {
    pub id: Uuid,
    pub identity_type: IdentityType,
    pub external_id: Option<String>,
    pub display_name: String,
    pub metadata: serde_json::Value,
    pub organization_id: Option<Uuid>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Request to create a new identity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateIdentityRequest {
    pub identity_type: IdentityType,
    pub external_id: Option<String>,
    pub display_name: String,
    pub metadata: Option<serde_json::Value>,
    pub organization_id: Option<Uuid>,
}

/// A cryptographic key or wallet address bound to an identity
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct IdentityKey {
    pub id: Uuid,
    pub identity_id: Uuid,
    pub key_type: KeyType,
    pub public_key: String,
    pub chain: Option<String>,
    pub label: Option<String>,
    pub is_primary: bool,
    pub verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "key_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KeyType {
    WalletAddress,
    SigningKey,
    ApiKey,
    DeviceId,
}

/// A credential attached to an identity (KYC status, risk score, etc.)
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Credential {
    pub id: Uuid,
    pub identity_id: Uuid,
    pub credential_type: CredentialType,
    pub provider: String,
    pub value: serde_json::Value,
    pub expires_at: Option<DateTime<Utc>>,
    pub verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "credential_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CredentialType {
    KycLevel,
    RiskScore,
    Jurisdiction,
    SanctionsStatus,
    AccreditedInvestor,
    Custom,
}

// ============================================================================
// Policy Types
// ============================================================================

/// A policy definition with Rego source
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Policy {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub version: String,
    pub rego_source: String,
    pub is_active: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Request to create or update a policy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePolicyRequest {
    pub name: String,
    pub description: Option<String>,
    pub rego_source: String,
}

/// An action to be checked against policies
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Action {
    pub action_type: ActionType,
    pub amount: Option<String>,
    pub asset: Option<String>,
    pub source_address: Option<String>,
    pub target_address: Option<String>,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ActionType {
    Withdrawal,
    Deposit,
    Transfer,
    Swap,
    Trade,
    ApiCall,
    ConfigChange,
    Custom,
}

/// Context for policy evaluation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionContext {
    pub ip_address: Option<String>,
    pub device_id: Option<String>,
    pub user_agent: Option<String>,
    pub geo_location: Option<String>,
    pub timestamp: DateTime<Utc>,
    pub session_id: Option<String>,
    pub metadata: serde_json::Value,
}

/// Request to check an action against policies
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckActionRequest {
    pub identity_id: Uuid,
    pub action: Action,
    pub context: ActionContext,
}

/// A policy evaluated while computing a decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedPolicy {
    pub policy_id: Uuid,
    pub policy_version: String,
}

/// Result of a policy check
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDecision {
    pub decision_id: Uuid,
    pub decision: Decision,
    pub reasons: Vec<String>,
    pub required_approvers: Vec<String>,
    pub policy_id: Uuid,
    pub policy_version: String,
    #[serde(default)]
    pub evaluated_policies: Vec<EvaluatedPolicy>,
    pub evaluated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "decision", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Decision {
    Allow,
    Deny,
    RequireApproval,
}

// ============================================================================
// Movement / Event Types
// ============================================================================

/// An immutable event in the movement ledger
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct MovementEvent {
    pub id: Uuid,
    pub sequence_number: i64,
    pub event_type: EventType,
    pub actor_id: Uuid,
    pub policy_decision_id: Option<Uuid>,
    pub payload: serde_json::Value,
    pub previous_hash: String,
    pub event_hash: String,
    pub anchor_batch_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEventRequest {
    pub event_type: EventType,
    pub actor_id: Uuid,
    pub policy_decision_id: Option<Uuid>,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "event_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EventType {
    PolicyDecision,
    IdentityCreated,
    IdentityUpdated,
    KeyAttached,
    KeyDetached,
    CredentialAdded,
    CredentialUpdated,
    ApprovalRequested,
    ApprovalGranted,
    ApprovalRejected,
    PolicyCreated,
    PolicyUpdated,
    AnchorBatchCreated,
    SystemEvent,
    SessionRevoked,
}

// ============================================================================
// Approval Types
// ============================================================================

/// A pending approval request
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Approval {
    pub id: Uuid,
    pub decision_id: Uuid,
    pub identity_id: Uuid,
    pub action: serde_json::Value,
    pub required_role: String,
    pub status: ApprovalStatus,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub rejection_reason: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "approval_status", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
}

// ============================================================================
// Anchor Types
// ============================================================================

/// A batch of events anchored to blockchain(s)
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AnchorBatch {
    pub id: Uuid,
    pub merkle_root: String,
    pub start_sequence: i64,
    pub end_sequence: i64,
    pub event_count: i32,
    pub ethereum_tx_hash: Option<String>,
    pub ethereum_block: Option<i64>,
    pub solana_tx_signature: Option<String>,
    pub solana_slot: Option<i64>,
    pub status: AnchorStatus,
    pub created_at: DateTime<Utc>,
    pub anchored_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "anchor_status", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AnchorStatus {
    Pending,
    Anchoring,
    Confirmed,
    Failed,
}

// ============================================================================
// API Response Types
// ============================================================================

/// Standard API response wrapper
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<ApiError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub details: Option<serde_json::Value>,
}

impl<T> ApiResponse<T> {
    pub fn success(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            success: false,
            data: None,
            error: Some(ApiError {
                code: code.into(),
                message: message.into(),
                details: None,
            }),
        }
    }
}

/// Paginated response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaginatedResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i32,
    pub per_page: i32,
    pub total_pages: i32,
}

impl<T> PaginatedResponse<T> {
    pub fn new(items: Vec<T>, total: i64, page: i32, per_page: i32) -> Self {
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as i32;
        Self {
            items,
            total,
            page,
            per_page,
            total_pages,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json;

    // ====================================================================
    // Enum Serialization — SCREAMING_SNAKE_CASE must roundtrip
    // ====================================================================

    #[test]
    fn test_decision_serialization() {
        assert_eq!(
            serde_json::to_string(&Decision::Allow).unwrap(),
            "\"ALLOW\""
        );
        assert_eq!(serde_json::to_string(&Decision::Deny).unwrap(), "\"DENY\"");
        assert_eq!(
            serde_json::to_string(&Decision::RequireApproval).unwrap(),
            "\"REQUIRE_APPROVAL\""
        );
    }

    #[test]
    fn test_decision_deserialization() {
        assert_eq!(
            serde_json::from_str::<Decision>("\"ALLOW\"").unwrap(),
            Decision::Allow
        );
        assert_eq!(
            serde_json::from_str::<Decision>("\"DENY\"").unwrap(),
            Decision::Deny
        );
        assert_eq!(
            serde_json::from_str::<Decision>("\"REQUIRE_APPROVAL\"").unwrap(),
            Decision::RequireApproval
        );
    }

    #[test]
    fn test_decision_rejects_lowercase() {
        assert!(
            serde_json::from_str::<Decision>("\"allow\"").is_err(),
            "Decision should reject lowercase — API contract is SCREAMING_SNAKE_CASE"
        );
    }

    #[test]
    fn test_identity_type_roundtrip() {
        for variant in [
            IdentityType::Human,
            IdentityType::Agent,
            IdentityType::Organization,
        ] {
            let json = serde_json::to_string(&variant).unwrap();
            let back: IdentityType = serde_json::from_str(&json).unwrap();
            assert_eq!(variant, back);
        }
    }

    #[test]
    fn test_action_type_roundtrip() {
        let types = vec![
            ActionType::Withdrawal,
            ActionType::Deposit,
            ActionType::Transfer,
            ActionType::Swap,
            ActionType::Trade,
            ActionType::ApiCall,
            ActionType::ConfigChange,
            ActionType::Custom,
        ];
        for t in types {
            let json = serde_json::to_string(&t).unwrap();
            let back: ActionType = serde_json::from_str(&json).unwrap();
            assert_eq!(t, back);
        }
    }

    #[test]
    fn test_approval_status_roundtrip() {
        for s in [
            ApprovalStatus::Pending,
            ApprovalStatus::Approved,
            ApprovalStatus::Rejected,
            ApprovalStatus::Expired,
        ] {
            let json = serde_json::to_string(&s).unwrap();
            let back: ApprovalStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(s, back);
        }
    }

    #[test]
    fn test_anchor_status_roundtrip() {
        for s in [
            AnchorStatus::Pending,
            AnchorStatus::Anchoring,
            AnchorStatus::Confirmed,
            AnchorStatus::Failed,
        ] {
            let json = serde_json::to_string(&s).unwrap();
            let back: AnchorStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(s, back);
        }
    }

    #[test]
    fn test_event_type_all_variants_serialize() {
        // Ensures no variant is accidentally skipped
        let types = vec![
            EventType::PolicyDecision,
            EventType::IdentityCreated,
            EventType::IdentityUpdated,
            EventType::KeyAttached,
            EventType::KeyDetached,
            EventType::CredentialAdded,
            EventType::CredentialUpdated,
            EventType::ApprovalRequested,
            EventType::ApprovalGranted,
            EventType::ApprovalRejected,
            EventType::PolicyCreated,
            EventType::PolicyUpdated,
            EventType::AnchorBatchCreated,
            EventType::SystemEvent,
            EventType::SessionRevoked,
        ];
        for t in &types {
            let json = serde_json::to_string(t).unwrap();
            assert!(json.starts_with('"') && json.ends_with('"'));
        }
        assert_eq!(
            types.len(),
            15,
            "If you add a new EventType variant, add a test for it here"
        );
    }

    // ====================================================================
    // ApiResponse
    // ====================================================================

    #[test]
    fn test_api_response_success() {
        let resp = ApiResponse::success("hello");
        assert!(resp.success);
        assert_eq!(resp.data, Some("hello"));
        assert!(resp.error.is_none());
    }

    #[test]
    fn test_api_response_error() {
        let resp = ApiResponse::<()>::error("NOT_FOUND", "Identity not found");
        assert!(!resp.success);
        assert!(resp.data.is_none());
        let err = resp.error.unwrap();
        assert_eq!(err.code, "NOT_FOUND");
        assert_eq!(err.message, "Identity not found");
        assert!(err.details.is_none());
    }

    #[test]
    fn test_api_response_serializes() {
        let resp = ApiResponse::success(42);
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"success\":true"));
        assert!(json.contains("\"data\":42"));
    }

    // ====================================================================
    // PaginatedResponse — pagination math
    // ====================================================================

    #[test]
    fn test_pagination_exact_fit() {
        let resp = PaginatedResponse::new(vec![1, 2, 3], 30, 1, 10);
        assert_eq!(resp.total_pages, 3);
    }

    #[test]
    fn test_pagination_with_remainder() {
        let resp = PaginatedResponse::new(vec![1], 31, 4, 10);
        assert_eq!(
            resp.total_pages, 4,
            "31 items / 10 per page = 4 pages (ceil)"
        );
    }

    #[test]
    fn test_pagination_single_item() {
        let resp = PaginatedResponse::new(vec![1], 1, 1, 10);
        assert_eq!(resp.total_pages, 1);
    }

    #[test]
    fn test_pagination_zero_items() {
        let resp = PaginatedResponse::<()>::new(vec![], 0, 1, 10);
        assert_eq!(resp.total_pages, 0);
        assert_eq!(resp.items.len(), 0);
    }

    #[test]
    fn test_pagination_preserves_metadata() {
        let resp = PaginatedResponse::new(vec!["a", "b"], 100, 3, 25);
        assert_eq!(resp.page, 3);
        assert_eq!(resp.per_page, 25);
        assert_eq!(resp.total, 100);
        assert_eq!(resp.total_pages, 4);
    }

    // ====================================================================
    // Complex Type Serialization
    // ====================================================================

    #[test]
    fn test_check_action_request_deserializes() {
        let json = r#"{
            "identity_id": "00000000-0000-0000-0000-000000000001",
            "action": {
                "action_type": "WITHDRAWAL",
                "amount": "50000",
                "asset": "USDC",
                "source_address": null,
                "target_address": "0xabc",
                "metadata": {}
            },
            "context": {
                "ip_address": "1.2.3.4",
                "device_id": null,
                "user_agent": "bot/1.0",
                "geo_location": null,
                "timestamp": "2024-01-01T00:00:00Z",
                "session_id": null,
                "metadata": {}
            }
        }"#;

        let req: CheckActionRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.action.action_type, ActionType::Withdrawal);
        assert_eq!(req.action.amount.as_deref(), Some("50000"));
        assert_eq!(req.action.asset.as_deref(), Some("USDC"));
        assert_eq!(req.context.ip_address.as_deref(), Some("1.2.3.4"));
    }

    #[test]
    fn test_create_identity_request_minimal() {
        let json = r#"{
            "identity_type": "AGENT",
            "display_name": "Trading Bot v1"
        }"#;

        let req: CreateIdentityRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.identity_type, IdentityType::Agent);
        assert_eq!(req.display_name, "Trading Bot v1");
        assert!(req.external_id.is_none());
        assert!(req.metadata.is_none());
    }
}
