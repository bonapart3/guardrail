//! GuardRail Shared Types and Utilities
//!
//! This crate contains common types, errors, and utilities used across all GuardRail services.

pub mod crypto;
pub mod errors;
pub mod types;

pub use crypto::{
    compute_event_hash, compute_merkle_root, generate_merkle_proof, sha256_hex, verify_event_hash,
    verify_merkle_proof, MerkleProof, ProofElement, ProofPosition, GENESIS_HASH,
};
pub use errors::*;
pub use types::*;
