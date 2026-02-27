//! Error types for GuardRail

use thiserror::Error;

/// Main error type for GuardRail services
#[derive(Error, Debug)]
pub enum GuardRailError {
    // Database errors
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    // Serialization errors
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    // Authentication/Authorization errors
    #[error("Authentication failed: {0}")]
    Authentication(String),

    #[error("Authorization denied: {0}")]
    Authorization(String),

    #[error("Invalid token: {0}")]
    InvalidToken(String),

    #[error("Token expired")]
    TokenExpired,

    // Identity errors
    #[error("Identity not found: {0}")]
    IdentityNotFound(String),

    #[error("Identity already exists: {0}")]
    IdentityAlreadyExists(String),

    #[error("Key already bound to identity: {0}")]
    KeyAlreadyBound(String),

    // Policy errors
    #[error("Policy not found: {0}")]
    PolicyNotFound(String),

    #[error("Policy evaluation failed: {0}")]
    PolicyEvaluation(String),

    #[error("Invalid Rego syntax: {0}")]
    InvalidRego(String),

    // Event errors
    #[error("Event not found: {0}")]
    EventNotFound(String),

    #[error("Hash chain integrity violation at sequence {0}")]
    HashChainViolation(i64),

    // Approval errors
    #[error("Approval not found: {0}")]
    ApprovalNotFound(String),

    #[error("Approval already processed")]
    ApprovalAlreadyProcessed,

    #[error("Approval expired")]
    ApprovalExpired,

    // Anchor errors
    #[error("Anchor batch not found: {0}")]
    AnchorNotFound(String),

    #[error("Blockchain transaction failed: {0}")]
    BlockchainTransaction(String),

    #[error("Chain anchor error: {0}")]
    ChainAnchor(String),

    // Validation errors
    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Invalid input: {field} - {message}")]
    InvalidField { field: String, message: String },

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    // Auth errors
    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    // Generic errors
    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Service unavailable: {0}")]
    ServiceUnavailable(String),

    // External service errors
    #[error("KYC provider error: {0}")]
    KycProvider(String),

    #[error("External service unavailable: {0}")]
    ExternalService(String),

    // Generic errors
    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Not implemented: {0}")]
    NotImplemented(String),

    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    #[error("Resource conflict: {0}")]
    Conflict(String),
}

impl GuardRailError {
    /// Get the HTTP status code for this error
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Authentication(_)
            | Self::InvalidToken(_)
            | Self::TokenExpired
            | Self::Unauthorized(_) => 401,
            Self::Authorization(_) => 403,
            Self::IdentityNotFound(_)
            | Self::PolicyNotFound(_)
            | Self::EventNotFound(_)
            | Self::ApprovalNotFound(_)
            | Self::AnchorNotFound(_)
            | Self::NotFound(_) => 404,
            Self::Validation(_)
            | Self::InvalidField { .. }
            | Self::InvalidInput(_)
            | Self::InvalidRego(_) => 400,
            Self::IdentityAlreadyExists(_)
            | Self::KeyAlreadyBound(_)
            | Self::ApprovalAlreadyProcessed
            | Self::Conflict(_) => 409,
            Self::ApprovalExpired => 410,
            Self::RateLimitExceeded => 429,
            Self::ExternalService(_) | Self::KycProvider(_) | Self::ServiceUnavailable(_) => 502,
            Self::NotImplemented(_) => 501,
            _ => 500,
        }
    }

    /// Get the error code for API responses
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Database(_) => "DATABASE_ERROR",
            Self::Authentication(_) => "AUTHENTICATION_FAILED",
            Self::Authorization(_) => "AUTHORIZATION_DENIED",
            Self::InvalidToken(_) => "INVALID_TOKEN",
            Self::TokenExpired => "TOKEN_EXPIRED",
            Self::Unauthorized(_) => "UNAUTHORIZED",
            Self::IdentityNotFound(_) => "IDENTITY_NOT_FOUND",
            Self::IdentityAlreadyExists(_) => "IDENTITY_ALREADY_EXISTS",
            Self::KeyAlreadyBound(_) => "KEY_ALREADY_BOUND",
            Self::PolicyNotFound(_) => "POLICY_NOT_FOUND",
            Self::PolicyEvaluation(_) => "POLICY_EVALUATION_FAILED",
            Self::InvalidRego(_) => "INVALID_REGO",
            Self::EventNotFound(_) => "EVENT_NOT_FOUND",
            Self::HashChainViolation(_) => "HASH_CHAIN_VIOLATION",
            Self::ApprovalNotFound(_) => "APPROVAL_NOT_FOUND",
            Self::ApprovalAlreadyProcessed => "APPROVAL_ALREADY_PROCESSED",
            Self::ApprovalExpired => "APPROVAL_EXPIRED",
            Self::AnchorNotFound(_) => "ANCHOR_NOT_FOUND",
            Self::BlockchainTransaction(_) => "BLOCKCHAIN_TX_FAILED",
            Self::ChainAnchor(_) => "CHAIN_ANCHOR_ERROR",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::InvalidField { .. } => "INVALID_FIELD",
            Self::InvalidInput(_) => "INVALID_INPUT",
            Self::KycProvider(_) => "KYC_PROVIDER_ERROR",
            Self::ExternalService(_) => "EXTERNAL_SERVICE_ERROR",
            Self::ServiceUnavailable(_) => "SERVICE_UNAVAILABLE",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Internal(_) => "INTERNAL_ERROR",
            Self::NotImplemented(_) => "NOT_IMPLEMENTED",
            Self::RateLimitExceeded => "RATE_LIMIT_EXCEEDED",
            Self::Conflict(_) => "RESOURCE_CONFLICT",
            Self::Json(_) => "JSON_ERROR",
        }
    }
}

/// Result type alias for GuardRail operations
pub type Result<T> = std::result::Result<T, GuardRailError>;

#[cfg(test)]
mod tests {
    use super::*;

    // ====================================================================
    // Status Code Mapping — every HTTP status code must be correct
    // ====================================================================

    #[test]
    fn test_authentication_errors_are_401() {
        assert_eq!(
            GuardRailError::Authentication("bad creds".into()).status_code(),
            401
        );
        assert_eq!(
            GuardRailError::InvalidToken("expired".into()).status_code(),
            401
        );
        assert_eq!(GuardRailError::TokenExpired.status_code(), 401);
        assert_eq!(
            GuardRailError::Unauthorized("no access".into()).status_code(),
            401
        );
    }

    #[test]
    fn test_authorization_errors_are_403() {
        assert_eq!(
            GuardRailError::Authorization("insufficient role".into()).status_code(),
            403
        );
    }

    #[test]
    fn test_not_found_errors_are_404() {
        assert_eq!(
            GuardRailError::IdentityNotFound("id1".into()).status_code(),
            404
        );
        assert_eq!(
            GuardRailError::PolicyNotFound("id2".into()).status_code(),
            404
        );
        assert_eq!(
            GuardRailError::EventNotFound("id3".into()).status_code(),
            404
        );
        assert_eq!(
            GuardRailError::ApprovalNotFound("id4".into()).status_code(),
            404
        );
        assert_eq!(
            GuardRailError::AnchorNotFound("id5".into()).status_code(),
            404
        );
        assert_eq!(
            GuardRailError::NotFound("generic".into()).status_code(),
            404
        );
    }

    #[test]
    fn test_validation_errors_are_400() {
        assert_eq!(
            GuardRailError::Validation("bad data".into()).status_code(),
            400
        );
        assert_eq!(
            GuardRailError::InvalidField {
                field: "email".into(),
                message: "required".into()
            }
            .status_code(),
            400
        );
        assert_eq!(
            GuardRailError::InvalidInput("garbage".into()).status_code(),
            400
        );
        assert_eq!(
            GuardRailError::InvalidRego("syntax".into()).status_code(),
            400
        );
    }

    #[test]
    fn test_conflict_errors_are_409() {
        assert_eq!(
            GuardRailError::IdentityAlreadyExists("dup".into()).status_code(),
            409
        );
        assert_eq!(
            GuardRailError::KeyAlreadyBound("key".into()).status_code(),
            409
        );
        assert_eq!(GuardRailError::ApprovalAlreadyProcessed.status_code(), 409);
        assert_eq!(
            GuardRailError::Conflict("resource".into()).status_code(),
            409
        );
    }

    #[test]
    fn test_approval_expired_is_410() {
        assert_eq!(GuardRailError::ApprovalExpired.status_code(), 410);
    }

    #[test]
    fn test_rate_limit_is_429() {
        assert_eq!(GuardRailError::RateLimitExceeded.status_code(), 429);
    }

    #[test]
    fn test_external_service_errors_are_502() {
        assert_eq!(
            GuardRailError::ExternalService("timeout".into()).status_code(),
            502
        );
        assert_eq!(
            GuardRailError::KycProvider("down".into()).status_code(),
            502
        );
        assert_eq!(
            GuardRailError::ServiceUnavailable("maintenance".into()).status_code(),
            502
        );
    }

    #[test]
    fn test_not_implemented_is_501() {
        assert_eq!(
            GuardRailError::NotImplemented("feature X".into()).status_code(),
            501
        );
    }

    #[test]
    fn test_internal_errors_are_500() {
        assert_eq!(GuardRailError::Internal("panic".into()).status_code(), 500);
        assert_eq!(
            GuardRailError::PolicyEvaluation("crash".into()).status_code(),
            500
        );
        assert_eq!(GuardRailError::HashChainViolation(42).status_code(), 500);
        assert_eq!(
            GuardRailError::BlockchainTransaction("failed".into()).status_code(),
            500
        );
        assert_eq!(
            GuardRailError::ChainAnchor("error".into()).status_code(),
            500
        );
    }

    // ====================================================================
    // Error Code Mapping — every API code must be a non-empty string
    // ====================================================================

    #[test]
    fn test_all_error_codes_are_screaming_snake_case() {
        let errors: Vec<GuardRailError> = vec![
            GuardRailError::Authentication("x".into()),
            GuardRailError::Authorization("x".into()),
            GuardRailError::InvalidToken("x".into()),
            GuardRailError::TokenExpired,
            GuardRailError::Unauthorized("x".into()),
            GuardRailError::IdentityNotFound("x".into()),
            GuardRailError::IdentityAlreadyExists("x".into()),
            GuardRailError::KeyAlreadyBound("x".into()),
            GuardRailError::PolicyNotFound("x".into()),
            GuardRailError::PolicyEvaluation("x".into()),
            GuardRailError::InvalidRego("x".into()),
            GuardRailError::EventNotFound("x".into()),
            GuardRailError::HashChainViolation(1),
            GuardRailError::ApprovalNotFound("x".into()),
            GuardRailError::ApprovalAlreadyProcessed,
            GuardRailError::ApprovalExpired,
            GuardRailError::AnchorNotFound("x".into()),
            GuardRailError::BlockchainTransaction("x".into()),
            GuardRailError::ChainAnchor("x".into()),
            GuardRailError::Validation("x".into()),
            GuardRailError::InvalidField {
                field: "f".into(),
                message: "m".into(),
            },
            GuardRailError::InvalidInput("x".into()),
            GuardRailError::KycProvider("x".into()),
            GuardRailError::ExternalService("x".into()),
            GuardRailError::ServiceUnavailable("x".into()),
            GuardRailError::NotFound("x".into()),
            GuardRailError::Internal("x".into()),
            GuardRailError::NotImplemented("x".into()),
            GuardRailError::RateLimitExceeded,
            GuardRailError::Conflict("x".into()),
        ];

        for err in &errors {
            let code = err.error_code();
            assert!(
                !code.is_empty(),
                "Error code must not be empty for {:?}",
                err
            );
            assert!(
                code.chars().all(|c| c.is_ascii_uppercase() || c == '_'),
                "Error code '{}' must be SCREAMING_SNAKE_CASE for {:?}",
                code,
                err
            );
        }
    }

    // ====================================================================
    // Display / Error Messages
    // ====================================================================

    #[test]
    fn test_error_display_contains_context() {
        let err = GuardRailError::IdentityNotFound("user_123".into());
        let msg = format!("{}", err);
        assert!(
            msg.contains("user_123"),
            "Error message should contain the identity ID"
        );
    }

    #[test]
    fn test_hash_chain_violation_contains_sequence() {
        let err = GuardRailError::HashChainViolation(42);
        let msg = format!("{}", err);
        assert!(
            msg.contains("42"),
            "Should contain the violation sequence number"
        );
    }
}
