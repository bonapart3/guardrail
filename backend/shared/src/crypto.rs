//! Cryptographic utilities for GuardRail
//!
//! Includes hash chain implementation for tamper-evident event logging.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

/// Genesis hash used as the first "previous hash" in the chain
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";
pub const SERVICE_AUTH_HEADER: &str = "x-service-auth";
pub const SERVICE_TIMESTAMP_HEADER: &str = "x-service-timestamp";
pub const SERVICE_SIGNATURE_HEADER: &str = "x-service-signature";
pub const AUTHENTICATED_USER_ID_HEADER: &str = "x-authenticated-user-id";
pub const AUTHENTICATED_USER_ROLE_HEADER: &str = "x-authenticated-user-role";
pub const AUTHENTICATED_ORG_ID_HEADER: &str = "x-authenticated-org-id";

/// Canonical string for authenticated-actor headers, included in service HMAC payloads.
pub fn canonicalize_service_actor_context(
    authenticated_user_id: Option<&str>,
    authenticated_user_role: Option<&str>,
    authenticated_org_id: Option<&str>,
) -> String {
    let authenticated_user_id = authenticated_user_id.unwrap_or("").trim();
    let authenticated_user_role = authenticated_user_role.unwrap_or("").trim();
    let authenticated_org_id = authenticated_org_id.unwrap_or("").trim();

    if authenticated_user_id.is_empty()
        && authenticated_user_role.is_empty()
        && authenticated_org_id.is_empty()
    {
        return String::new();
    }

    format!(
        "uid={}\nrole={}\norg={}",
        authenticated_user_id, authenticated_user_role, authenticated_org_id
    )
}

/// Compute SHA-256 hash of data and return as hex string
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

fn service_signing_payload(
    method: &str,
    path: &str,
    query: Option<&str>,
    timestamp: i64,
    body: &str,
    actor_context: Option<&str>,
) -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        method.to_uppercase(),
        path,
        query.unwrap_or(""),
        timestamp,
        body,
        actor_context.unwrap_or("")
    )
}

/// Compute HMAC-SHA256 signature for internal service requests.
pub fn sign_service_request(
    secret: &str,
    method: &str,
    path: &str,
    query: Option<&str>,
    timestamp: i64,
    body: &str,
) -> String {
    sign_service_request_with_context(secret, method, path, query, timestamp, body, None)
}

/// Compute HMAC-SHA256 signature for internal service requests with an authenticated context.
pub fn sign_service_request_with_context(
    secret: &str,
    method: &str,
    path: &str,
    query: Option<&str>,
    timestamp: i64,
    body: &str,
    actor_context: Option<&str>,
) -> String {
    let payload = service_signing_payload(method, path, query, timestamp, body, actor_context);
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC supports keys of any size");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Verify HMAC-SHA256 signature for internal service requests.
pub fn verify_service_request_signature(
    secret: &str,
    method: &str,
    path: &str,
    query: Option<&str>,
    timestamp: i64,
    body: &str,
    signature_hex: &str,
) -> bool {
    verify_service_request_signature_with_context(
        secret,
        method,
        path,
        query,
        timestamp,
        body,
        None,
        signature_hex,
    )
}

/// Verify HMAC-SHA256 signature for internal service requests with an authenticated context.
#[allow(clippy::too_many_arguments)]
pub fn verify_service_request_signature_with_context(
    secret: &str,
    method: &str,
    path: &str,
    query: Option<&str>,
    timestamp: i64,
    body: &str,
    actor_context: Option<&str>,
    signature_hex: &str,
) -> bool {
    let payload = service_signing_payload(method, path, query, timestamp, body, actor_context);
    let signature = match hex::decode(signature_hex) {
        Ok(bytes) => bytes,
        Err(_) => return false,
    };

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC supports keys of any size");
    mac.update(payload.as_bytes());
    mac.verify_slice(&signature).is_ok()
}

/// Compute hash for an event in the chain
///
/// The hash is computed from:
/// - sequence_number
/// - event_type
/// - actor_id
/// - payload (JSON string)
/// - previous_hash
/// - timestamp
pub fn compute_event_hash(
    sequence_number: i64,
    event_type: &str,
    actor_id: &str,
    payload: &str,
    previous_hash: &str,
    timestamp: &str,
) -> String {
    let data = format!(
        "{}:{}:{}:{}:{}:{}",
        sequence_number, event_type, actor_id, payload, previous_hash, timestamp
    );
    sha256_hex(data.as_bytes())
}

/// Verify that an event's hash is valid given its data and previous hash
pub fn verify_event_hash(
    sequence_number: i64,
    event_type: &str,
    actor_id: &str,
    payload: &str,
    previous_hash: &str,
    timestamp: &str,
    expected_hash: &str,
) -> bool {
    let computed = compute_event_hash(
        sequence_number,
        event_type,
        actor_id,
        payload,
        previous_hash,
        timestamp,
    );
    computed == expected_hash
}

/// Merkle tree node for anchoring
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MerkleNode {
    pub hash: String,
    pub left: Option<Box<MerkleNode>>,
    pub right: Option<Box<MerkleNode>>,
}

/// Build a Merkle tree from a list of event hashes
pub fn build_merkle_tree(hashes: &[String]) -> Option<MerkleNode> {
    if hashes.is_empty() {
        return None;
    }

    // Create leaf nodes
    let mut nodes: Vec<MerkleNode> = hashes
        .iter()
        .map(|h| MerkleNode {
            hash: h.clone(),
            left: None,
            right: None,
        })
        .collect();

    // If odd number, duplicate last
    if nodes.len() % 2 == 1 {
        nodes.push(nodes.last().unwrap().clone());
    }

    // Build tree bottom-up
    while nodes.len() > 1 {
        let mut next_level = Vec::new();

        for chunk in nodes.chunks(2) {
            let left = chunk[0].clone();
            let right = chunk.get(1).cloned().unwrap_or_else(|| left.clone());

            let combined = format!("{}{}", left.hash, right.hash);
            let parent_hash = sha256_hex(combined.as_bytes());

            next_level.push(MerkleNode {
                hash: parent_hash,
                left: Some(Box::new(left)),
                right: Some(Box::new(right)),
            });
        }

        nodes = next_level;
    }

    nodes.into_iter().next()
}

/// Get the Merkle root hash from a list of event hashes
pub fn compute_merkle_root(hashes: &[String]) -> Option<String> {
    build_merkle_tree(hashes).map(|node| node.hash)
}

/// A Merkle proof for verifying inclusion of an event in an anchored batch
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MerkleProof {
    pub event_hash: String,
    pub proof_hashes: Vec<ProofElement>,
    pub merkle_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofElement {
    pub hash: String,
    pub position: ProofPosition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProofPosition {
    Left,
    Right,
}

/// Generate a Merkle proof for a specific event hash
pub fn generate_merkle_proof(hashes: &[String], target_index: usize) -> Option<MerkleProof> {
    if target_index >= hashes.len() || hashes.is_empty() {
        return None;
    }

    let event_hash = hashes[target_index].clone();
    let mut proof_hashes = Vec::new();
    let mut current_hashes = hashes.to_vec();
    let mut index = target_index;

    // Pad to even length
    if current_hashes.len() % 2 == 1 {
        current_hashes.push(current_hashes.last().unwrap().clone());
    }

    while current_hashes.len() > 1 {
        let sibling_index = if index.is_multiple_of(2) {
            index + 1
        } else {
            index - 1
        };
        let position = if index.is_multiple_of(2) {
            ProofPosition::Right
        } else {
            ProofPosition::Left
        };

        proof_hashes.push(ProofElement {
            hash: current_hashes[sibling_index].clone(),
            position,
        });

        // Compute next level
        let mut next_level = Vec::new();
        for chunk in current_hashes.chunks(2) {
            let combined = format!("{}{}", chunk[0], chunk[1]);
            next_level.push(sha256_hex(combined.as_bytes()));
        }

        current_hashes = next_level;
        if current_hashes.len() % 2 == 1 && current_hashes.len() > 1 {
            current_hashes.push(current_hashes.last().unwrap().clone());
        }
        index /= 2;
    }

    Some(MerkleProof {
        event_hash,
        proof_hashes,
        merkle_root: current_hashes[0].clone(),
    })
}

/// Verify a Merkle proof
pub fn verify_merkle_proof(proof: &MerkleProof) -> bool {
    let mut current_hash = proof.event_hash.clone();

    for element in &proof.proof_hashes {
        let combined = match element.position {
            ProofPosition::Left => format!("{}{}", element.hash, current_hash),
            ProofPosition::Right => format!("{}{}", current_hash, element.hash),
        };
        current_hash = sha256_hex(combined.as_bytes());
    }

    current_hash == proof.merkle_root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_hex() {
        let hash = sha256_hex(b"hello");
        assert_eq!(
            hash,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn test_event_hash_chain() {
        let hash1 = compute_event_hash(
            1,
            "POLICY_DECISION",
            "user1",
            "{}",
            GENESIS_HASH,
            "2024-01-01T00:00:00Z",
        );
        let hash2 = compute_event_hash(
            2,
            "POLICY_DECISION",
            "user2",
            "{}",
            &hash1,
            "2024-01-01T00:01:00Z",
        );

        assert!(verify_event_hash(
            1,
            "POLICY_DECISION",
            "user1",
            "{}",
            GENESIS_HASH,
            "2024-01-01T00:00:00Z",
            &hash1
        ));
        assert!(verify_event_hash(
            2,
            "POLICY_DECISION",
            "user2",
            "{}",
            &hash1,
            "2024-01-01T00:01:00Z",
            &hash2
        ));
    }

    #[test]
    fn test_merkle_tree() {
        let hashes = vec![
            sha256_hex(b"event1"),
            sha256_hex(b"event2"),
            sha256_hex(b"event3"),
            sha256_hex(b"event4"),
        ];

        let root = compute_merkle_root(&hashes);
        assert!(root.is_some());

        // Generate and verify proof for each event
        for (i, hash) in hashes.iter().enumerate() {
            let proof = generate_merkle_proof(&hashes, i).unwrap();
            assert_eq!(proof.event_hash, *hash);
            assert!(verify_merkle_proof(&proof));
        }
    }

    #[test]
    fn test_service_request_signature_roundtrip() {
        let secret = concat!("test", "-secret");
        let method = "POST";
        let path = "/api/v1/check";
        let query = Some("page=1");
        let timestamp = 1_700_000_000;
        let body = r#"{"foo":"bar"}"#;

        let signature = sign_service_request(secret, method, path, query, timestamp, body);
        assert!(verify_service_request_signature(
            secret, method, path, query, timestamp, body, &signature
        ));
        assert!(!verify_service_request_signature(
            secret,
            method,
            path,
            query,
            timestamp,
            r#"{"foo":"baz"}"#,
            &signature
        ));
    }

    #[test]
    fn test_service_request_signature_actor_context_binding() {
        let secret = concat!("test", "-secret");
        let method = "POST";
        let path = "/api/v1/approvals/123/approve";
        let query = None;
        let timestamp = 1_700_000_000;
        let body = r#"{"comment":"approved"}"#;
        let signed_actor_context =
            canonicalize_service_actor_context(Some("user-1"), Some("admin"), Some("org-1"));

        let signature = sign_service_request_with_context(
            secret,
            method,
            path,
            query,
            timestamp,
            body,
            Some(&signed_actor_context),
        );

        assert!(verify_service_request_signature_with_context(
            secret,
            method,
            path,
            query,
            timestamp,
            body,
            Some(&signed_actor_context),
            &signature
        ));

        let tampered_actor_context =
            canonicalize_service_actor_context(Some("user-2"), Some("admin"), Some("org-1"));
        assert!(!verify_service_request_signature_with_context(
            secret,
            method,
            path,
            query,
            timestamp,
            body,
            Some(&tampered_actor_context),
            &signature
        ));
    }

    #[test]
    fn test_service_actor_context_empty_when_headers_absent() {
        assert_eq!(
            canonicalize_service_actor_context(None, None, None),
            String::new()
        );
    }

    // ====================================================================
    // Hardened Edge-Case Tests — HMAC Security
    // ====================================================================

    #[test]
    fn test_wrong_secret_rejects_signature() {
        // An attacker with a different secret must NOT be able to forge a valid sig
        let method = "POST";
        let path = "/api/v1/check";
        let timestamp = 1_700_000_000;
        let body = r#"{"action":"transfer"}"#;

        let sig = sign_service_request("correct_secret", method, path, None, timestamp, body);

        assert!(
            !verify_service_request_signature(
                "wrong_secret",
                method,
                path,
                None,
                timestamp,
                body,
                &sig
            ),
            "Signature signed with one secret must not verify with a different secret"
        );
    }

    #[test]
    fn test_garbage_hex_signature_rejected() {
        // Non-hex or truncated signatures must be rejected gracefully (no panic)
        assert!(!verify_service_request_signature(
            "secret",
            "GET",
            "/foo",
            None,
            0,
            "",
            "not_valid_hex_at_all!!!"
        ));
        assert!(!verify_service_request_signature(
            "secret", "GET", "/foo", None, 0, "", "" // empty signature
        ));
        assert!(!verify_service_request_signature(
            "secret", "GET", "/foo", None, 0, "", "abcd" // too short, but valid hex
        ));
    }

    #[test]
    fn test_method_case_is_normalized() {
        // Signing with "post" vs "POST" — our code uppercases the method
        let sig_lower = sign_service_request("s", "post", "/p", None, 1, "b");
        let sig_upper = sign_service_request("s", "POST", "/p", None, 1, "b");
        assert_eq!(sig_lower, sig_upper, "Method should be case-insensitive");
    }

    #[test]
    fn test_empty_body_signing() {
        // Health checks / GETs send empty bodies — ensure this roundtrips
        let sig = sign_service_request("secret", "GET", "/health", None, 1_700_000_000, "");
        assert!(verify_service_request_signature(
            "secret",
            "GET",
            "/health",
            None,
            1_700_000_000,
            "",
            &sig
        ));
    }

    #[test]
    fn test_query_string_affects_signature() {
        let sig_no_query = sign_service_request("s", "GET", "/api", None, 1, "");
        let sig_with_query = sign_service_request("s", "GET", "/api", Some("page=1"), 1, "");
        assert_ne!(
            sig_no_query, sig_with_query,
            "Adding a query string must change the signature"
        );
    }

    // ====================================================================
    // Hardened Edge-Case Tests — Event Hash Chain
    // ====================================================================

    #[test]
    fn test_event_hash_deterministic() {
        // Same inputs → identical hash every time (critical for audit replay)
        let h1 = compute_event_hash(
            1,
            "TRANSFER",
            "actor1",
            "{}",
            GENESIS_HASH,
            "2024-01-01T00:00:00Z",
        );
        let h2 = compute_event_hash(
            1,
            "TRANSFER",
            "actor1",
            "{}",
            GENESIS_HASH,
            "2024-01-01T00:00:00Z",
        );
        assert_eq!(h1, h2, "Identical inputs must produce identical hashes");
    }

    #[test]
    fn test_tampered_payload_detected() {
        let original = compute_event_hash(
            1,
            "TRANSFER",
            "user1",
            r#"{"amount":100}"#,
            GENESIS_HASH,
            "2024-01-01T00:00:00Z",
        );

        // Attacker changes amount
        assert!(
            !verify_event_hash(
                1,
                "TRANSFER",
                "user1",
                r#"{"amount":999}"#,
                GENESIS_HASH,
                "2024-01-01T00:00:00Z",
                &original
            ),
            "Tampered payload must not match original hash"
        );
    }

    #[test]
    fn test_tampered_sequence_number_detected() {
        let original = compute_event_hash(
            5,
            "TRANSFER",
            "user1",
            "{}",
            GENESIS_HASH,
            "2024-01-01T00:00:00Z",
        );

        // Attacker tries to reorder events by changing sequence number
        assert!(
            !verify_event_hash(
                6,
                "TRANSFER",
                "user1",
                "{}",
                GENESIS_HASH,
                "2024-01-01T00:00:00Z",
                &original
            ),
            "Changed sequence number must invalidate hash"
        );
    }

    #[test]
    fn test_previous_hash_affects_event_hash() {
        let h1 = compute_event_hash(1, "TRANSFER", "u", "{}", "aaa", "t");
        let h2 = compute_event_hash(1, "TRANSFER", "u", "{}", "bbb", "t");
        assert_ne!(
            h1, h2,
            "Different previous hash must produce different event hash (chain linkage)"
        );
    }

    // ====================================================================
    // Hardened Edge-Case Tests — Merkle Tree
    // ====================================================================

    #[test]
    fn test_merkle_empty_tree() {
        // Empty input → None
        assert!(
            compute_merkle_root(&[]).is_none(),
            "Empty hash list must return None"
        );
        assert!(
            build_merkle_tree(&[]).is_none(),
            "Empty hash list must return None for tree"
        );
    }

    #[test]
    fn test_merkle_single_element() {
        let hashes = vec![sha256_hex(b"only_event")];
        let root = compute_merkle_root(&hashes).unwrap();
        // Implementation duplicates single element and hashes H(a||a) — correct Merkle behavior
        let expected = sha256_hex(format!("{}{}", hashes[0], hashes[0]).as_bytes());
        assert_eq!(
            root, expected,
            "Single-element Merkle root should be H(a||a)"
        );

        // Proof for a single element should still verify
        let proof = generate_merkle_proof(&hashes, 0).unwrap();
        assert!(verify_merkle_proof(&proof));
    }

    #[test]
    fn test_merkle_odd_count() {
        // 3 elements — tests the duplication/padding logic
        let hashes = vec![sha256_hex(b"a"), sha256_hex(b"b"), sha256_hex(b"c")];
        let root = compute_merkle_root(&hashes).unwrap();
        assert!(!root.is_empty());

        // All 3 proofs must verify
        for i in 0..3 {
            let proof = generate_merkle_proof(&hashes, i).unwrap();
            assert!(verify_merkle_proof(&proof), "Proof failed for index {}", i);
        }
    }

    #[test]
    fn test_merkle_proof_rejects_wrong_root() {
        let hashes = vec![sha256_hex(b"a"), sha256_hex(b"b")];
        let mut proof = generate_merkle_proof(&hashes, 0).unwrap();

        // Tamper with the root
        proof.merkle_root = sha256_hex(b"fake_root");
        assert!(
            !verify_merkle_proof(&proof),
            "Proof against a fake root must fail"
        );
    }

    #[test]
    fn test_merkle_proof_rejects_wrong_event_hash() {
        let hashes = vec![
            sha256_hex(b"a"),
            sha256_hex(b"b"),
            sha256_hex(b"c"),
            sha256_hex(b"d"),
        ];
        let mut proof = generate_merkle_proof(&hashes, 1).unwrap();

        // Attacker substitutes a different event hash
        proof.event_hash = sha256_hex(b"fake_event");
        assert!(
            !verify_merkle_proof(&proof),
            "Proof with substituted event hash must fail"
        );
    }

    #[test]
    fn test_merkle_out_of_bounds_index() {
        let hashes = vec![sha256_hex(b"a"), sha256_hex(b"b")];
        assert!(
            generate_merkle_proof(&hashes, 5).is_none(),
            "Out-of-bounds index must return None"
        );
        assert!(
            generate_merkle_proof(&[], 0).is_none(),
            "Empty hashes with any index must return None"
        );
    }

    #[test]
    fn test_merkle_large_tree() {
        // 128 elements — exercises multiple tree levels
        let hashes: Vec<String> = (0..128)
            .map(|i| sha256_hex(format!("event_{}", i).as_bytes()))
            .collect();
        let root = compute_merkle_root(&hashes).unwrap();
        assert!(!root.is_empty());

        // Spot-check proofs at boundaries
        for i in [0, 1, 63, 64, 126, 127] {
            let proof = generate_merkle_proof(&hashes, i).unwrap();
            assert!(
                verify_merkle_proof(&proof),
                "Proof failed for index {} in 128-element tree",
                i
            );
        }
    }
}
