//! GuardRail Chain Anchor Service
//!
//! Periodically anchors event batches to Ethereum L2 and Solana blockchains
//! using Merkle tree commitments.

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use ethers::{
    prelude::*,
    providers::{Http, Provider},
    types::Address,
};
use guardrail_shared::{
    verify_merkle_proof, AnchorBatch, AnchorStatus, ApiResponse, GuardRailError, MerkleProof,
    PaginatedResponse, ProofElement, Result, AUTHENTICATED_ORG_ID_HEADER,
    AUTHENTICATED_USER_ID_HEADER, AUTHENTICATED_USER_ROLE_HEADER, SERVICE_SIGNATURE_HEADER,
    SERVICE_TIMESTAMP_HEADER,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solana_client::rpc_client::RpcClient;
use solana_sdk::commitment_config::CommitmentConfig;
use solana_sdk::{
    instruction::{AccountMeta, Instruction},
    message::Message,
    pubkey::Pubkey,
    signature::{EncodableKey, Keypair, Signer},
    transaction::Transaction,
};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

abigen!(
    GuardRailTrustScoreContract,
    r#"[
        function submitScore(bytes32 agentId, uint8 score) external
        function getTrustScore(bytes32 agentId) external view returns (uint8 score, uint256 weightedSum, uint256 totalWeight, uint64 updatedAt)
    ]"#
);

// ============================================================================
// Application State
// ============================================================================

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<AnchorConfig>,
    pub ethereum: Arc<RwLock<Option<EthereumAnchor>>>,
    pub solana: Arc<RwLock<Option<SolanaAnchor>>>,
    pub service_auth_secret: String,
    pub signature_max_skew_secs: i64,
}

#[derive(Clone, Debug)]
pub struct AnchorConfig {
    pub batch_size: usize,
    pub batch_min_events: usize,
    pub anchor_interval_secs: u64,
    pub ethereum_enabled: bool,
    pub solana_enabled: bool,
    pub ethereum_rpc_url: Option<String>,
    pub ethereum_contract_address: Option<String>,
    pub ethereum_trust_score_contract_address: Option<String>,
    pub solana_rpc_url: Option<String>,
    pub solana_program_id: Option<String>,
}

impl Default for AnchorConfig {
    fn default() -> Self {
        Self {
            batch_size: 1000,
            batch_min_events: 1,
            anchor_interval_secs: 3600, // 1 hour
            ethereum_enabled: false, // Base off by default; set ETHEREUM_ENABLED=true for dual-chain
            solana_enabled: false,
            ethereum_rpc_url: None,
            ethereum_contract_address: None,
            ethereum_trust_score_contract_address: None,
            solana_rpc_url: None,
            solana_program_id: None,
        }
    }
}

pub struct EthereumAnchor {
    pub provider: Provider<Http>,
    pub contract_address: Address,
    pub wallet: LocalWallet,
}

pub struct SolanaAnchor {
    pub client: RpcClient,
    pub program_id: Pubkey,
    pub payer: Keypair,
}

// ============================================================================
// Request/Response Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct ListBatchesQuery {
    pub page: Option<i32>,
    pub per_page: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub ethereum_connected: bool,
    pub solana_connected: bool,
    pub pending_batches: i64,
}

#[derive(Debug, Serialize)]
pub struct AnchorStats {
    pub total_batches: i64,
    pub confirmed_batches: i64,
    pub pending_batches: i64,
    pub failed_batches: i64,
    pub total_events_anchored: i64,
    pub last_anchor_time: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Serialize)]
pub struct BatchDetail {
    pub batch: AnchorBatch,
    pub event_hashes: Vec<String>,
    pub verification_status: VerificationStatus,
}

#[derive(Debug, Serialize)]
pub struct VerificationStatus {
    pub ethereum_verified: Option<bool>,
    pub solana_verified: Option<bool>,
    pub merkle_root_matches: bool,
}

#[derive(Debug, Deserialize)]
pub struct ManualAnchorRequest {
    pub max_events: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct AnchorResult {
    pub batch_id: Uuid,
    pub merkle_root: String,
    pub event_count: i32,
    pub ethereum_tx_hash: Option<String>,
    pub solana_tx_signature: Option<String>,
    pub status: AnchorStatus,
}

#[derive(Debug, Deserialize)]
pub struct SubmitTrustScoreRequest {
    pub agent_id: Uuid,
    pub score: u8,
}

#[derive(Debug, Serialize)]
pub struct SubmitTrustScoreResponse {
    pub agent_id: Uuid,
    pub score: u8,
    pub ethereum_tx_hash: String,
    pub ethereum_block: i64,
}

#[derive(Debug, Serialize)]
pub struct TrustScoreResponse {
    pub agent_id: Uuid,
    pub score: u8,
    pub weighted_sum: String,
    pub total_weight: String,
    pub updated_at: i64,
}

/// Request to verify an event's inclusion in an anchored batch (for auditors).
#[derive(Debug, Deserialize)]
pub struct VerifyProofRequest {
    pub batch_id: Uuid,
    pub event_hash: String,
    pub proof_hashes: Vec<ProofElement>,
}

/// Response for verify_proof (exposed via SDK for light-client verifiability).
#[derive(Debug, Serialize)]
pub struct VerifyProofResponse {
    pub verified: bool,
    pub batch_id: Uuid,
    pub merkle_root: String,
}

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

// ============================================================================
// Merkle Tree Implementation
// ============================================================================

/// Build a Merkle tree from event hashes and return the root
pub fn build_merkle_root(event_hashes: &[String]) -> String {
    if event_hashes.is_empty() {
        return "0".repeat(64);
    }

    if event_hashes.len() == 1 {
        return event_hashes[0].clone();
    }

    let mut current_level: Vec<String> = event_hashes.to_vec();

    // Pad to power of 2 if needed
    while current_level.len().count_ones() != 1 {
        current_level.push(current_level.last().unwrap().clone());
    }

    while current_level.len() > 1 {
        let mut next_level = Vec::new();

        for chunk in current_level.chunks(2) {
            let mut hasher = Sha256::new();
            hasher.update(&chunk[0]);
            hasher.update(&chunk[1]);
            next_level.push(hex::encode(hasher.finalize()));
        }

        current_level = next_level;
    }

    current_level[0].clone()
}

// ============================================================================
// Blockchain Anchoring
// ============================================================================

/// Anchor to Ethereum L2 (Base/Arbitrum)
async fn anchor_to_ethereum(
    ethereum: &EthereumAnchor,
    merkle_root: &str,
    batch_id: &Uuid,
    event_count: u32,
) -> Result<(String, i64)> {
    // ABI for storeBatch(bytes32 merkleRoot, bytes32 batchId, uint32 eventCount)
    abigen!(
        GuardRailAnchor,
        r#"[
            function storeBatch(bytes32 merkleRoot, bytes32 batchId, uint32 eventCount) external
            function getBatch(bytes32 batchId) external view returns (bytes32 merkleRoot, uint32 eventCount, uint256 timestamp)
        ]"#
    );

    let client = SignerMiddleware::new(ethereum.provider.clone(), ethereum.wallet.clone());
    let client = Arc::new(client);

    let contract = GuardRailAnchor::new(ethereum.contract_address, client);

    // Convert merkle root to bytes32
    let root_bytes: [u8; 32] = hex::decode(merkle_root)
        .map_err(|e| GuardRailError::ChainAnchor(format!("Invalid merkle root: {}", e)))?
        .try_into()
        .map_err(|_| GuardRailError::ChainAnchor("Merkle root must be 32 bytes".to_string()))?;

    // Convert batch ID to bytes32
    let batch_bytes: [u8; 32] = {
        let mut bytes = [0u8; 32];
        bytes[..16].copy_from_slice(batch_id.as_bytes());
        bytes
    };

    // Send transaction
    let tx = contract
        .store_batch(root_bytes, batch_bytes, event_count)
        .send()
        .await
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to send tx: {}", e)))?
        .await
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to confirm tx: {}", e)))?
        .ok_or_else(|| GuardRailError::ChainAnchor("Transaction not found".to_string()))?;

    let tx_hash = format!("{:?}", tx.transaction_hash);
    let block_number = tx.block_number.map(|b| b.as_u64() as i64).unwrap_or(0);

    Ok((tx_hash, block_number))
}

fn uuid_to_bytes32(id: &Uuid) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(id.as_bytes());
    bytes
}

async fn submit_trust_score_to_ethereum(
    ethereum: &EthereumAnchor,
    contract_address: Address,
    agent_id: Uuid,
    score: u8,
) -> Result<(String, i64)> {
    let client = SignerMiddleware::new(ethereum.provider.clone(), ethereum.wallet.clone());
    let client = Arc::new(client);
    let contract = GuardRailTrustScoreContract::new(contract_address, client);

    let tx = contract
        .submit_score(uuid_to_bytes32(&agent_id), score)
        .send()
        .await
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to send trust score tx: {}", e)))?
        .await
        .map_err(|e| {
            GuardRailError::ChainAnchor(format!("Failed to confirm trust score tx: {}", e))
        })?
        .ok_or_else(|| {
            GuardRailError::ChainAnchor("Trust score transaction not found".to_string())
        })?;

    let tx_hash = format!("{:?}", tx.transaction_hash);
    let block_number = tx.block_number.map(|b| b.as_u64() as i64).unwrap_or(0);

    Ok((tx_hash, block_number))
}

async fn read_trust_score_from_ethereum(
    ethereum: &EthereumAnchor,
    contract_address: Address,
    agent_id: Uuid,
) -> Result<(u8, String, String, i64)> {
    let client = SignerMiddleware::new(ethereum.provider.clone(), ethereum.wallet.clone());
    let client = Arc::new(client);
    let contract = GuardRailTrustScoreContract::new(contract_address, client);

    let (score, weighted_sum, total_weight, updated_at) = contract
        .get_trust_score(uuid_to_bytes32(&agent_id))
        .call()
        .await
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to read trust score: {}", e)))?;

    Ok((
        score,
        weighted_sum.to_string(),
        total_weight.to_string(),
        updated_at as i64,
    ))
}

#[cfg(feature = "compressed-nfts")]
async fn anchor_to_solana_compressed(
    solana: &SolanaAnchor,
    merkle_root: &str,
    batch_id: &Uuid,
    event_count: u32,
) -> Result<(String, i64)> {
    // Append merkle root into an SPL compressed merkle tree.
    // Tree must be created up front and configured with payer as authority.
    let tree_pubkey: Pubkey = std::env::var("SOLANA_COMPRESSION_TREE_PUBKEY")
        .map_err(|_| {
            GuardRailError::ChainAnchor(
                "SOLANA_COMPRESSION_TREE_PUBKEY is required for compressed Solana anchoring"
                    .to_string(),
            )
        })?
        .parse()
        .map_err(|e| {
            GuardRailError::ChainAnchor(format!("Invalid SOLANA_COMPRESSION_TREE_PUBKEY: {}", e))
        })?;

    let compression_program_id: Pubkey = std::env::var("SOLANA_COMPRESSION_PROGRAM_ID")
        .unwrap_or_else(|_| spl_account_compression::id().to_string())
        .parse()
        .map_err(|e| {
            GuardRailError::ChainAnchor(format!("Invalid SOLANA_COMPRESSION_PROGRAM_ID: {}", e))
        })?;

    let noop_program_id: Pubkey = std::env::var("SOLANA_NOOP_PROGRAM_ID")
        .unwrap_or_else(|_| "noopb9bkMVfRPU8AsbpTUg8AQkHtKwMYZiFUjNRtMmV".to_string())
        .parse()
        .map_err(|e| {
            GuardRailError::ChainAnchor(format!("Invalid SOLANA_NOOP_PROGRAM_ID: {}", e))
        })?;

    let leaf: [u8; 32] = hex::decode(merkle_root)
        .map_err(|e| GuardRailError::ChainAnchor(format!("Invalid merkle root: {}", e)))?
        .try_into()
        .map_err(|_| GuardRailError::ChainAnchor("Merkle root must be 32 bytes".to_string()))?;

    // Anchor instruction discriminator for SPL compression `append([u8;32])`.
    let mut data = Vec::with_capacity(40);
    let discriminator = {
        let mut hasher = Sha256::new();
        hasher.update(b"global:append");
        let hash = hasher.finalize();
        hash[..8].to_vec()
    };
    data.extend_from_slice(&discriminator);
    data.extend_from_slice(&leaf);

    let instruction = Instruction {
        program_id: compression_program_id,
        accounts: vec![
            AccountMeta::new(tree_pubkey, false), // merkle_tree (mut)
            AccountMeta::new_readonly(solana.payer.pubkey(), true), // authority (signer)
            AccountMeta::new_readonly(noop_program_id, false), // noop program
        ],
        data,
    };

    let recent_blockhash = solana
        .client
        .get_latest_blockhash()
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to get blockhash: {}", e)))?;

    let transaction = Transaction::new_signed_with_payer(
        std::slice::from_ref(&instruction),
        Some(&solana.payer.pubkey()),
        &[&solana.payer],
        recent_blockhash,
    );

    let signature = solana
        .client
        .send_and_confirm_transaction_with_spinner(&transaction)
        .map_err(|e| {
            GuardRailError::ChainAnchor(format!("Failed compressed Solana anchor tx: {}", e))
        })?;

    let slot = solana
        .client
        .get_slot()
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to get slot: {}", e)))?;

    tracing::info!(
        "Compressed Solana anchor written for batch {} (events: {})",
        batch_id,
        event_count
    );

    Ok((signature.to_string(), slot as i64))
}

/// Anchor to Solana (raw program or compressed mint when compressed-nfts enabled)
async fn anchor_to_solana(
    solana: &SolanaAnchor,
    merkle_root: &str,
    batch_id: &Uuid,
    event_count: u32,
) -> Result<(String, i64)> {
    #[cfg(feature = "compressed-nfts")]
    {
        match anchor_to_solana_compressed(solana, merkle_root, batch_id, event_count).await {
            Ok((sig, slot)) => return Ok((sig, slot)),
            Err(e) => {
                tracing::warn!(
                    "Compressed Solana anchor unavailable (falling back to standard program call): {}",
                    e
                );
            }
        }
    }

    let state_pda = Pubkey::find_program_address(&[b"state"], &solana.program_id).0;
    let batch_pda =
        Pubkey::find_program_address(&[b"batch", batch_id.as_bytes()], &solana.program_id).0;
    let authorized_anchor_pda = Pubkey::find_program_address(
        &[b"authorized", solana.payer.pubkey().as_ref()],
        &solana.program_id,
    )
    .0;

    let state_account = solana.client.get_account(&state_pda).map_err(|e| {
        GuardRailError::ChainAnchor(format!(
            "Failed to fetch GuardRail state PDA {}: {}",
            state_pda, e
        ))
    })?;

    let (program_authority, last_nonce) = decode_guardrail_state_account(&state_account.data)?;
    let nonce = last_nonce.checked_add(1).ok_or_else(|| {
        GuardRailError::ChainAnchor("Nonce overflow in GuardRail state".to_string())
    })?;

    // Build instruction data (store_batch_v2)
    // Format: [discriminator(8)] [batch_id(16)] [merkle_root(32)] [event_count(4)] [nonce(8)]
    let mut data = Vec::with_capacity(68);

    // Discriminator for "store_batch_v2" (first 8 bytes of SHA256("global:store_batch_v2"))
    let discriminator = {
        let mut hasher = Sha256::new();
        hasher.update(b"global:store_batch_v2");
        let hash = hasher.finalize();
        hash[..8].to_vec()
    };
    data.extend_from_slice(&discriminator);

    // batch_id
    data.extend_from_slice(batch_id.as_bytes());

    // merkle_root
    let root_bytes = hex::decode(merkle_root)
        .map_err(|e| GuardRailError::ChainAnchor(format!("Invalid merkle root: {}", e)))?;
    if root_bytes.len() != 32 {
        return Err(GuardRailError::ChainAnchor(format!(
            "Invalid merkle root length: expected 32 bytes, got {}",
            root_bytes.len()
        )));
    }
    data.extend_from_slice(&root_bytes);

    // event_count
    data.extend_from_slice(&event_count.to_le_bytes());
    // nonce
    data.extend_from_slice(&nonce.to_le_bytes());

    let mut accounts = vec![
        AccountMeta::new(state_pda, false),            // state (mut)
        AccountMeta::new(batch_pda, false),            // batch PDA (mut, init_if_needed)
        AccountMeta::new(solana.payer.pubkey(), true), // anchor signer/payer
        AccountMeta::new_readonly(
            "11111111111111111111111111111111"
                .parse::<Pubkey>()
                .map_err(|e| {
                    GuardRailError::ChainAnchor(format!("Failed to parse system program id: {}", e))
                })?,
            false,
        ), // system program
    ];
    if solana.payer.pubkey() != program_authority {
        // Optional authorized anchor account is only required for delegated signers.
        accounts.push(AccountMeta::new_readonly(authorized_anchor_pda, false));
    }

    // Create instruction
    let instruction = Instruction {
        program_id: solana.program_id,
        accounts,
        data,
    };

    // Build and send transaction
    let recent_blockhash = solana
        .client
        .get_latest_blockhash()
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to get blockhash: {}", e)))?;

    let instruction_clone = instruction.clone();
    let _message = Message::new(
        std::slice::from_ref(&instruction_clone),
        Some(&solana.payer.pubkey()),
    );
    let transaction = Transaction::new_signed_with_payer(
        std::slice::from_ref(&instruction_clone),
        Some(&solana.payer.pubkey()),
        &[&solana.payer],
        recent_blockhash,
    );

    let signature = solana
        .client
        .send_and_confirm_transaction_with_spinner(&transaction)
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to send tx: {}", e)))?;

    let slot = solana
        .client
        .get_slot()
        .map_err(|e| GuardRailError::ChainAnchor(format!("Failed to get slot: {}", e)))?;

    Ok((signature.to_string(), slot as i64))
}

fn decode_guardrail_state_account(data: &[u8]) -> Result<(Pubkey, u64)> {
    // Anchor account format: [8-byte discriminator][borsh-encoded fields...]
    // ProgramState fields:
    // authority: Pubkey (32)
    // total_batches: u64 (8)
    // total_events: u64 (8)
    // last_nonce: u64 (8)
    // paused: bool (1)
    // bump: u8 (1)
    const MIN_STATE_LEN: usize = 8 + 32 + 8 + 8 + 8 + 1 + 1;
    if data.len() < MIN_STATE_LEN {
        return Err(GuardRailError::ChainAnchor(format!(
            "ProgramState account too small: {} bytes",
            data.len()
        )));
    }
    let body = &data[8..];
    let authority = Pubkey::new_from_array(body[0..32].try_into().map_err(|_| {
        GuardRailError::ChainAnchor("Invalid authority bytes in ProgramState".to_string())
    })?);
    let last_nonce = u64::from_le_bytes(body[48..56].try_into().map_err(|_| {
        GuardRailError::ChainAnchor("Invalid nonce bytes in ProgramState".to_string())
    })?);
    Ok((authority, last_nonce))
}

// ============================================================================
// Batch Creation and Anchoring
// ============================================================================

async fn create_and_anchor_batch(
    state: &AppState,
    max_events_override: Option<usize>,
    enforce_min_events: bool,
) -> Result<Option<AnchorResult>> {
    let max_events = max_events_override
        .unwrap_or(state.config.batch_size)
        .max(1);

    // Get unanchored events
    let events = sqlx::query!(
        r#"
        SELECT id, sequence_number, event_hash
        FROM movement_events
        WHERE anchor_batch_id IS NULL
        ORDER BY sequence_number ASC
        LIMIT $1
        "#,
        max_events as i64,
    )
    .fetch_all(&state.db)
    .await?;

    if events.is_empty() {
        return Ok(None);
    }

    if enforce_min_events && events.len() < state.config.batch_min_events {
        tracing::info!(
            "Skipping anchor: {} events queued (< min threshold {})",
            events.len(),
            state.config.batch_min_events
        );
        return Ok(None);
    }

    let event_hashes: Vec<String> = events.iter().map(|e| e.event_hash.clone()).collect();
    let event_ids: Vec<Uuid> = events.iter().map(|e| e.id).collect();
    let start_sequence = events.first().unwrap().sequence_number;
    let end_sequence = events.last().unwrap().sequence_number;
    let event_count = events.len() as i32;

    // Build Merkle root
    let merkle_root = build_merkle_root(&event_hashes);

    // Create batch record
    let batch_id = Uuid::new_v4();
    let now = chrono::Utc::now();

    sqlx::query!(
        r#"
        INSERT INTO anchor_batches (id, merkle_root, start_sequence, end_sequence, event_count, status, created_at)
        VALUES ($1, $2, $3, $4, $5, 'PENDING'::anchor_status, $6)
        "#,
        batch_id,
        merkle_root,
        start_sequence,
        end_sequence,
        event_count,
        now,
    )
    .execute(&state.db)
    .await?;

    // Update status to anchoring
    sqlx::query!(
        "UPDATE anchor_batches SET status = 'ANCHORING'::anchor_status WHERE id = $1",
        batch_id,
    )
    .execute(&state.db)
    .await?;

    let mut ethereum_tx_hash: Option<String> = None;
    let mut ethereum_block: Option<i64> = None;
    let mut solana_tx_signature: Option<String> = None;
    let mut solana_slot: Option<i64> = None;
    let mut failed = false;

    // Anchor to Ethereum
    if state.config.ethereum_enabled {
        let eth = state.ethereum.read().await;
        if let Some(ethereum) = eth.as_ref() {
            match anchor_to_ethereum(ethereum, &merkle_root, &batch_id, event_count as u32).await {
                Ok((tx_hash, block)) => {
                    ethereum_tx_hash = Some(tx_hash);
                    ethereum_block = Some(block);
                    tracing::info!(
                        "Anchored batch {} to Ethereum: {}",
                        batch_id,
                        ethereum_tx_hash.as_ref().unwrap()
                    );
                }
                Err(e) => {
                    tracing::error!("Failed to anchor to Ethereum: {}", e);
                    failed = true;
                }
            }
        }
    }

    // Anchor to Solana
    if state.config.solana_enabled && !failed {
        let sol = state.solana.read().await;
        if let Some(solana) = sol.as_ref() {
            match anchor_to_solana(solana, &merkle_root, &batch_id, event_count as u32).await {
                Ok((sig, slot)) => {
                    solana_tx_signature = Some(sig);
                    solana_slot = Some(slot);
                    tracing::info!(
                        "Anchored batch {} to Solana: {}",
                        batch_id,
                        solana_tx_signature.as_ref().unwrap()
                    );
                }
                Err(e) => {
                    tracing::error!("Failed to anchor to Solana: {}", e);
                    failed = true;
                }
            }
        }
    }

    let status = if failed {
        AnchorStatus::Failed
    } else {
        AnchorStatus::Confirmed
    };

    // Update batch with results
    let anchored_at = if !failed {
        Some(chrono::Utc::now())
    } else {
        None
    };

    sqlx::query(
        r#"
        UPDATE anchor_batches
        SET status = $2::anchor_status,
            ethereum_tx_hash = $3,
            ethereum_block = $4,
            solana_tx_signature = $5,
            solana_slot = $6,
            anchored_at = $7
        WHERE id = $1
        "#,
    )
    .bind(batch_id)
    .bind(status)
    .bind(ethereum_tx_hash.clone())
    .bind(ethereum_block)
    .bind(solana_tx_signature.clone())
    .bind(solana_slot)
    .bind(anchored_at)
    .execute(&state.db)
    .await?;

    // Update events with batch ID (only if successful)
    if !failed {
        for event_id in &event_ids {
            sqlx::query!(
                "UPDATE movement_events SET anchor_batch_id = $1 WHERE id = $2",
                batch_id,
                event_id,
            )
            .execute(&state.db)
            .await?;
        }
    }

    Ok(Some(AnchorResult {
        batch_id,
        merkle_root,
        event_count,
        ethereum_tx_hash,
        solana_tx_signature,
        status,
    }))
}

// ============================================================================
// Handlers
// ============================================================================

async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let eth_connected = state.ethereum.read().await.is_some();
    let sol_connected = state.solana.read().await.is_some();

    let pending: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) as \"count!\" FROM anchor_batches WHERE status = 'PENDING'"
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "chain-anchor".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        ethereum_connected: eth_connected,
        solana_connected: sol_connected,
        pending_batches: pending,
    })
}

async fn live() -> impl IntoResponse {
    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "chain-anchor".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        ethereum_connected: false,
        solana_connected: false,
        pending_batches: 0,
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

async fn get_stats(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match get_stats_impl(&state.db).await {
        Ok(stats) => (StatusCode::OK, Json(ApiResponse::success(stats))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<AnchorStats>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn get_stats_impl(db: &PgPool) -> Result<AnchorStats> {
    let total: i64 = sqlx::query_scalar!("SELECT COUNT(*) as \"count!\" FROM anchor_batches")
        .fetch_one(db)
        .await?;

    let confirmed: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) as \"count!\" FROM anchor_batches WHERE status = 'CONFIRMED'"
    )
    .fetch_one(db)
    .await?;

    let pending: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) as \"count!\" FROM anchor_batches WHERE status IN ('PENDING', 'ANCHORING')"
    )
    .fetch_one(db)
    .await?;

    let failed: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) as \"count!\" FROM anchor_batches WHERE status = 'FAILED'"
    )
    .fetch_one(db)
    .await?;

    let total_events: i64 = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(event_count), 0) as \"sum!\" FROM anchor_batches WHERE status = 'CONFIRMED'"
    )
    .fetch_one(db)
    .await?;

    let last_anchor = sqlx::query_scalar!(
        "SELECT MAX(anchored_at) FROM anchor_batches WHERE status = 'CONFIRMED'"
    )
    .fetch_one(db)
    .await?;

    Ok(AnchorStats {
        total_batches: total,
        confirmed_batches: confirmed,
        pending_batches: pending,
        failed_batches: failed,
        total_events_anchored: total_events,
        last_anchor_time: last_anchor,
    })
}

async fn list_batches(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListBatchesQuery>,
) -> impl IntoResponse {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).min(100);
    let offset = (page - 1) * per_page;

    match list_batches_impl(&state.db, offset, per_page, query.status).await {
        Ok((batches, total)) => {
            let response = PaginatedResponse::new(batches, total, page, per_page);
            (StatusCode::OK, Json(ApiResponse::success(response)))
        }
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<PaginatedResponse<AnchorBatch>>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn list_batches_impl(
    db: &PgPool,
    offset: i32,
    limit: i32,
    status_filter: Option<String>,
) -> Result<(Vec<AnchorBatch>, i64)> {
    let batches = sqlx::query_as!(
        AnchorBatch,
        r#"
        SELECT id,
               merkle_root,
               start_sequence,
               end_sequence,
               event_count, 
               ethereum_tx_hash,
               ethereum_block,
               solana_tx_signature,
               solana_slot,
               status as "status!: AnchorStatus",
               created_at as "created_at!: DateTime<Utc>",
               anchored_at as "anchored_at?: DateTime<Utc>"
        FROM anchor_batches
        WHERE ($3::text IS NULL OR status::text = $3)
        ORDER BY created_at DESC
        LIMIT $1 OFFSET $2
        "#,
        limit as i64,
        offset as i64,
        status_filter,
    )
    .fetch_all(db)
    .await?;

    let total: i64 = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) as "count!"
        FROM anchor_batches
        WHERE ($1::text IS NULL OR status::text = $1)
        "#,
        status_filter,
    )
    .fetch_one(db)
    .await?;

    Ok((batches, total))
}

async fn get_batch(State(state): State<Arc<AppState>>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match get_batch_impl(&state.db, id).await {
        Ok(detail) => (StatusCode::OK, Json(ApiResponse::success(detail))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<BatchDetail>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn get_batch_impl(db: &PgPool, id: Uuid) -> Result<BatchDetail> {
    let batch = sqlx::query_as!(
        AnchorBatch,
        r#"
        SELECT id,
               merkle_root,
               start_sequence,
               end_sequence,
               event_count,
               ethereum_tx_hash,
               ethereum_block,
               solana_tx_signature,
               solana_slot,
               status as "status!: AnchorStatus",
               created_at as "created_at!: DateTime<Utc>",
               anchored_at as "anchored_at?: DateTime<Utc>"
        FROM anchor_batches
        WHERE id = $1
        "#,
        id,
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| GuardRailError::NotFound(format!("Batch {} not found", id)))?;

    // Get event hashes for this batch
    let events = sqlx::query!(
        "SELECT event_hash FROM movement_events WHERE anchor_batch_id = $1 ORDER BY sequence_number",
        id,
    )
    .fetch_all(db)
    .await?;

    let event_hashes: Vec<String> = events.iter().map(|e| e.event_hash.clone()).collect();

    // Verify merkle root matches
    let computed_root = build_merkle_root(&event_hashes);
    let merkle_root_matches = computed_root == batch.merkle_root;

    Ok(BatchDetail {
        batch,
        event_hashes,
        verification_status: VerificationStatus {
            ethereum_verified: None, // Would need to query on-chain
            solana_verified: None,   // Would need to query on-chain
            merkle_root_matches,
        },
    })
}

async fn trigger_anchor(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ManualAnchorRequest>,
) -> impl IntoResponse {
    let max_events_override = req
        .max_events
        .and_then(|v| if v > 0 { Some(v as usize) } else { None });
    let enforce_min_events = max_events_override.is_none();

    match create_and_anchor_batch(&state, max_events_override, enforce_min_events).await {
        Ok(Some(result)) => (StatusCode::OK, Json(ApiResponse::success(result))),
        Ok(None) => (
            StatusCode::OK,
            Json(ApiResponse::<AnchorResult>::error(
                "NO_EVENTS",
                "No unanchored events to process",
            )),
        ),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<AnchorResult>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn verify_proof(
    State(state): State<Arc<AppState>>,
    Json(req): Json<VerifyProofRequest>,
) -> impl IntoResponse {
    match verify_proof_impl(&state.db, &req).await {
        Ok(res) => (StatusCode::OK, Json(ApiResponse::success(res))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<VerifyProofResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn verify_proof_impl(db: &PgPool, req: &VerifyProofRequest) -> Result<VerifyProofResponse> {
    let batch = sqlx::query!(
        r#"
        SELECT id, merkle_root
        FROM anchor_batches
        WHERE id = $1 AND status = 'CONFIRMED'
        "#,
        req.batch_id,
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| {
        GuardRailError::NotFound(format!("Batch {} not found or not confirmed", req.batch_id))
    })?;

    let proof = MerkleProof {
        event_hash: req.event_hash.clone(),
        proof_hashes: req.proof_hashes.clone(),
        merkle_root: batch.merkle_root.clone(),
    };
    let verified = verify_merkle_proof(&proof);

    Ok(VerifyProofResponse {
        verified,
        batch_id: req.batch_id,
        merkle_root: batch.merkle_root,
    })
}

async fn submit_trust_score(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SubmitTrustScoreRequest>,
) -> impl IntoResponse {
    match submit_trust_score_impl(&state, req).await {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::success(response))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<SubmitTrustScoreResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn submit_trust_score_impl(
    state: &AppState,
    req: SubmitTrustScoreRequest,
) -> Result<SubmitTrustScoreResponse> {
    if req.score > 100 {
        return Err(GuardRailError::InvalidInput(
            "Trust score must be between 0 and 100".to_string(),
        ));
    }

    let trust_score_contract = state
        .config
        .ethereum_trust_score_contract_address
        .as_ref()
        .ok_or_else(|| {
            GuardRailError::InvalidInput(
                "ETHEREUM_TRUST_SCORE_CONTRACT_ADDRESS is not configured".to_string(),
            )
        })?;

    let contract_address: Address = trust_score_contract.parse().map_err(|e| {
        GuardRailError::InvalidInput(format!(
            "Invalid ETHEREUM_TRUST_SCORE_CONTRACT_ADDRESS: {}",
            e
        ))
    })?;

    let identity_exists = sqlx::query_scalar!(
        r#"
        SELECT id
        FROM identities
        WHERE id = $1 AND is_active = true
        "#,
        req.agent_id,
    )
    .fetch_optional(&state.db)
    .await?;

    if identity_exists.is_none() {
        return Err(GuardRailError::IdentityNotFound(req.agent_id.to_string()));
    }

    let eth = state.ethereum.read().await;
    let ethereum = eth.as_ref().ok_or_else(|| {
        GuardRailError::InvalidInput("Ethereum anchor is not configured".to_string())
    })?;

    let (tx_hash, block_number) =
        submit_trust_score_to_ethereum(ethereum, contract_address, req.agent_id, req.score).await?;

    Ok(SubmitTrustScoreResponse {
        agent_id: req.agent_id,
        score: req.score,
        ethereum_tx_hash: tx_hash,
        ethereum_block: block_number,
    })
}

async fn get_trust_score(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<Uuid>,
) -> impl IntoResponse {
    match get_trust_score_impl(&state, agent_id).await {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::success(response))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<TrustScoreResponse>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn get_trust_score_impl(state: &AppState, agent_id: Uuid) -> Result<TrustScoreResponse> {
    let trust_score_contract = state
        .config
        .ethereum_trust_score_contract_address
        .as_ref()
        .ok_or_else(|| {
            GuardRailError::InvalidInput(
                "ETHEREUM_TRUST_SCORE_CONTRACT_ADDRESS is not configured".to_string(),
            )
        })?;

    let contract_address: Address = trust_score_contract.parse().map_err(|e| {
        GuardRailError::InvalidInput(format!(
            "Invalid ETHEREUM_TRUST_SCORE_CONTRACT_ADDRESS: {}",
            e
        ))
    })?;

    let identity_exists = sqlx::query_scalar!(
        r#"
        SELECT id
        FROM identities
        WHERE id = $1 AND is_active = true
        "#,
        agent_id,
    )
    .fetch_optional(&state.db)
    .await?;

    if identity_exists.is_none() {
        return Err(GuardRailError::IdentityNotFound(agent_id.to_string()));
    }

    let eth = state.ethereum.read().await;
    let ethereum = eth.as_ref().ok_or_else(|| {
        GuardRailError::InvalidInput("Ethereum anchor is not configured".to_string())
    })?;

    let (score, weighted_sum, total_weight, updated_at) =
        read_trust_score_from_ethereum(ethereum, contract_address, agent_id).await?;

    Ok(TrustScoreResponse {
        agent_id,
        score,
        weighted_sum,
        total_weight,
        updated_at,
    })
}

async fn retry_batch(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match retry_batch_impl(&state, id).await {
        Ok(result) => (StatusCode::OK, Json(ApiResponse::success(result))),
        Err(e) => {
            let status =
                StatusCode::from_u16(e.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                Json(ApiResponse::<AnchorResult>::error(
                    e.error_code(),
                    e.to_string(),
                )),
            )
        }
    }
}

async fn retry_batch_impl(state: &AppState, id: Uuid) -> Result<AnchorResult> {
    // Get the failed batch
    let batch = sqlx::query!(
        r#"
        SELECT id, merkle_root, event_count, status::text as "status!"
        FROM anchor_batches
        WHERE id = $1
        "#,
        id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| GuardRailError::NotFound(format!("Batch {} not found", id)))?;

    if batch.status != "FAILED" {
        return Err(GuardRailError::InvalidInput(
            "Can only retry failed batches".to_string(),
        ));
    }

    // Update status to anchoring
    sqlx::query!(
        "UPDATE anchor_batches SET status = 'ANCHORING'::anchor_status WHERE id = $1",
        id,
    )
    .execute(&state.db)
    .await?;

    let mut ethereum_tx_hash: Option<String> = None;
    let mut ethereum_block: Option<i64> = None;
    let mut solana_tx_signature: Option<String> = None;
    let mut solana_slot: Option<i64> = None;
    let mut failed = false;

    // Retry Ethereum
    if state.config.ethereum_enabled {
        let eth = state.ethereum.read().await;
        if let Some(ethereum) = eth.as_ref() {
            match anchor_to_ethereum(ethereum, &batch.merkle_root, &id, batch.event_count as u32)
                .await
            {
                Ok((tx_hash, block)) => {
                    ethereum_tx_hash = Some(tx_hash);
                    ethereum_block = Some(block);
                }
                Err(e) => {
                    tracing::error!("Retry failed for Ethereum: {}", e);
                    failed = true;
                }
            }
        }
    }

    // Retry Solana
    if state.config.solana_enabled && !failed {
        let sol = state.solana.read().await;
        if let Some(solana) = sol.as_ref() {
            match anchor_to_solana(solana, &batch.merkle_root, &id, batch.event_count as u32).await
            {
                Ok((sig, slot)) => {
                    solana_tx_signature = Some(sig);
                    solana_slot = Some(slot);
                }
                Err(e) => {
                    tracing::error!("Retry failed for Solana: {}", e);
                    failed = true;
                }
            }
        }
    }

    let status = if failed {
        AnchorStatus::Failed
    } else {
        AnchorStatus::Confirmed
    };
    let anchored_at = if !failed {
        Some(chrono::Utc::now())
    } else {
        None
    };

    sqlx::query(
        r#"
        UPDATE anchor_batches
        SET status = $2::anchor_status,
            ethereum_tx_hash = COALESCE($3, ethereum_tx_hash),
            ethereum_block = COALESCE($4, ethereum_block),
            solana_tx_signature = COALESCE($5, solana_tx_signature),
            solana_slot = COALESCE($6, solana_slot),
            anchored_at = COALESCE($7, anchored_at)
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(status)
    .bind(ethereum_tx_hash.clone())
    .bind(ethereum_block)
    .bind(solana_tx_signature.clone())
    .bind(solana_slot)
    .bind(anchored_at)
    .execute(&state.db)
    .await?;

    Ok(AnchorResult {
        batch_id: id,
        merkle_root: batch.merkle_root,
        event_count: batch.event_count,
        ethereum_tx_hash,
        solana_tx_signature,
        status,
    })
}

// ============================================================================
// Background Scheduler
// ============================================================================

async fn run_scheduler(state: Arc<AppState>) {
    let interval_secs = state.config.anchor_interval_secs;

    loop {
        tokio::time::sleep(Duration::from_secs(interval_secs)).await;

        tracing::info!("Running scheduled anchor job");

        match create_and_anchor_batch(&state, None, true).await {
            Ok(Some(result)) => {
                tracing::info!(
                    "Anchored batch {} with {} events (status: {:?})",
                    result.batch_id,
                    result.event_count,
                    result.status
                );
            }
            Ok(None) => {
                tracing::debug!("No events to anchor");
            }
            Err(e) => {
                tracing::error!("Scheduled anchor failed: {}", e);
            }
        }
    }
}

// ============================================================================
// Router
// ============================================================================

fn create_router(state: Arc<AppState>) -> Router {
    let auth_state = state.clone();
    Router::new()
        // Health and stats
        .route("/health", get(health)) // auth
        .route("/health/ready", get(health)) // auth
        .route("/health/live", get(live)) // auth
        .route("/api/v1/anchors/stats", get(get_stats)) // auth
        // Batch management
        .route("/api/v1/anchors", get(list_batches)) // auth
        .route("/api/v1/anchors/:id", get(get_batch)) // auth
        // Manual operations
        .route("/api/v1/anchors/trigger", post(trigger_anchor))
        .route("/api/v1/anchors/verify-proof", post(verify_proof))
        .route("/api/v1/anchors/:id/retry", post(retry_batch))
        // Trust score DAO weighting (Ethereum/Base)
        .route("/api/v1/trust-scores", post(submit_trust_score))
        .route("/api/v1/trust-scores/:agent_id", get(get_trust_score)) // auth
        .with_state(state)
        .layer(middleware::from_fn_with_state(
            auth_state,
            internal_service_auth_middleware,
        ))
        .layer(TraceLayer::new_for_http())
}

// ============================================================================
// Offline verify-proof CLI (for auditors; no DB required)
// ============================================================================

fn run_verify_proof_cli(args: &[String]) -> bool {
    let mut event_hash = String::new();
    let mut merkle_root = String::new();
    let mut proof_json = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--event-hash" => {
                i += 1;
                if i < args.len() {
                    event_hash = args[i].clone();
                }
            }
            "--merkle-root" => {
                i += 1;
                if i < args.len() {
                    merkle_root = args[i].clone();
                }
            }
            "--proof" => {
                i += 1;
                if i < args.len() {
                    proof_json = args[i].clone();
                }
            }
            _ => {}
        }
        i += 1;
    }
    if event_hash.is_empty() || merkle_root.is_empty() || proof_json.is_empty() {
        eprintln!("Usage: chain-anchor verify-proof --event-hash <HASH> --merkle-root <ROOT> --proof '<JSON>'");
        eprintln!("  Proof JSON: [{{\"hash\":\"...\",\"position\":\"Left\"}}, ...]");
        return false;
    }
    let proof_hashes: Vec<ProofElement> = match serde_json::from_str(&proof_json) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Invalid proof JSON: {}", e);
            return false;
        }
    };
    let proof = MerkleProof {
        event_hash,
        proof_hashes,
        merkle_root,
    };
    let verified = verify_merkle_proof(&proof);
    println!("verified={}", verified);
    true
}

// ============================================================================
// Main
// ============================================================================

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|a| a.as_str()) == Some("verify-proof") {
        std::process::exit(if run_verify_proof_cli(&args[2..]) {
            0
        } else {
            1
        });
    }

    // Load environment variables
    dotenvy::dotenv().ok();
    let runtime_env = app_runtime_env();
    if is_structured_logging_env(&runtime_env) {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "chain_anchor=debug,tower_http=debug".into()),
            )
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "chain_anchor=debug,tower_http=debug".into()),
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
        .max_connections(5)
        .connect(&database_url)
        .await?;
    sqlx::migrate!("../../supabase/migrations").run(&db).await?;

    tracing::info!("Connected to database");

    // Load config
    let config = AnchorConfig {
        batch_size: std::env::var("ANCHOR_BATCH_SIZE")
            .or_else(|_| std::env::var("ANCHOR_BATCH_MAX_EVENTS"))
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1000),
        batch_min_events: std::env::var("ANCHOR_BATCH_MIN_EVENTS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1),
        anchor_interval_secs: std::env::var("ANCHOR_INTERVAL_SECS")
            .or_else(|_| std::env::var("ANCHOR_BATCH_INTERVAL_SECONDS"))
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
        ethereum_trust_score_contract_address: std::env::var(
            "ETHEREUM_TRUST_SCORE_CONTRACT_ADDRESS",
        )
        .ok(),
        solana_rpc_url: std::env::var("SOLANA_RPC_URL").ok(),
        solana_program_id: std::env::var("SOLANA_PROGRAM_ID").ok(),
    };

    // Initialize Ethereum (if enabled)
    let ethereum = if config.ethereum_enabled {
        if let (Some(rpc_url), Some(contract_addr), Ok(private_key)) = (
            &config.ethereum_rpc_url,
            &config.ethereum_contract_address,
            std::env::var("ETHEREUM_PRIVATE_KEY"),
        ) {
            let provider = Provider::<Http>::try_from(rpc_url.as_str())?;
            let wallet: LocalWallet = private_key.parse()?;
            let contract_address: Address = contract_addr.parse()?;

            tracing::info!("Ethereum anchor enabled: {}", contract_addr);

            Some(EthereumAnchor {
                provider,
                contract_address,
                wallet,
            })
        } else {
            tracing::warn!("Ethereum enabled but missing configuration");
            None
        }
    } else {
        None
    };

    // Initialize Solana (if enabled)
    let solana = if config.solana_enabled {
        if let (Some(rpc_url), Some(program_id_str)) =
            (&config.solana_rpc_url, &config.solana_program_id)
        {
            let client =
                RpcClient::new_with_commitment(rpc_url.clone(), CommitmentConfig::confirmed());
            let program_id: Pubkey = program_id_str
                .parse()
                .map_err(|e| anyhow::anyhow!("Invalid Solana program ID: {}", e))?;

            // Prefer keypair file path for easier local ops; fallback to base58 env.
            let payer = if let Ok(keypair_path) = std::env::var("SOLANA_KEYPAIR_PATH") {
                let expanded = if keypair_path.starts_with("~/") {
                    let home = std::env::var("USERPROFILE")
                        .or_else(|_| std::env::var("HOME"))
                        .unwrap_or_default();
                    format!("{}/{}", home, keypair_path.trim_start_matches("~/"))
                } else {
                    keypair_path
                };
                Keypair::read_from_file(&expanded)
                    .map_err(|e| anyhow::anyhow!("Failed to read SOLANA_KEYPAIR_PATH: {}", e))?
            } else if let Ok(private_key) = std::env::var("SOLANA_PRIVATE_KEY") {
                Keypair::from_base58_string(&private_key)
            } else {
                return Err(anyhow::anyhow!(
                    "Solana enabled but missing SOLANA_KEYPAIR_PATH or SOLANA_PRIVATE_KEY"
                ));
            };

            tracing::info!("Solana anchor enabled: {}", program_id);

            Some(SolanaAnchor {
                client,
                program_id,
                payer,
            })
        } else {
            tracing::warn!("Solana enabled but missing configuration");
            None
        }
    } else {
        None
    };

    // Create app state
    let state = Arc::new(AppState {
        db,
        config: Arc::new(config),
        ethereum: Arc::new(RwLock::new(ethereum)),
        solana: Arc::new(RwLock::new(solana)),
        service_auth_secret,
        signature_max_skew_secs,
    });

    // Start background scheduler
    let scheduler_state = state.clone();
    tokio::spawn(async move {
        run_scheduler(scheduler_state).await;
    });

    // Create router
    let app = create_router(state);

    // Start server
    let port = std::env::var("PORT").unwrap_or_else(|_| "3004".to_string());
    let bind_host = std::env::var("BIND_HOST")
        .or_else(|_| std::env::var("SERVICE_BIND_HOST"))
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    let addr = format!("{}:{}", bind_host, port);

    tracing::info!("Chain Anchor listening on {}", addr);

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
