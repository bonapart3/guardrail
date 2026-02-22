//! GuardRail Shared Types and Utilities
//!
//! This crate contains common types, errors, and utilities used across all GuardRail services.

pub mod crypto;
pub mod errors;
pub mod types;

pub use crypto::{
    canonicalize_service_actor_context, compute_event_hash, compute_merkle_root,
    generate_merkle_proof, sha256_hex, sign_service_request, sign_service_request_with_context,
    verify_event_hash, verify_merkle_proof, verify_service_request_signature,
    verify_service_request_signature_with_context, MerkleProof, ProofElement, ProofPosition,
    AUTHENTICATED_ORG_ID_HEADER, AUTHENTICATED_USER_ID_HEADER, AUTHENTICATED_USER_ROLE_HEADER,
    GENESIS_HASH, SERVICE_AUTH_HEADER, SERVICE_SIGNATURE_HEADER, SERVICE_TIMESTAMP_HEADER,
};
pub use errors::*;
pub use types::*;
