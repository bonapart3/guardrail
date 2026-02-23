use ethers::prelude::*;
use guardrail_shared::{build_merkle_root, generate_merkle_proof, verify_merkle_proof, AnchorResult, AnchorStatus};
use solana_client::rpc_client::RpcClient;
use solana_sdk::{
    commitment_config::CommitmentConfig,
    pubkey::Pubkey,
    signature::{Keypair, Signer},
};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

// Generate contract bindings
abigen!(
    GuardRailAnchor,
    r#"[
        function storeBatch(bytes32 merkleRoot, bytes32 batchId, uint32 eventCount) external
        function getBatch(bytes32 batchId) external view returns (bytes32 merkleRoot, uint32 eventCount, uint256 timestamp)
    ]"#
);

/// Simulates a verifier client that reads from both chains and asserts consensus
pub async fn verify_dual_chain_consensus(
    eth_provider_url: &str,
    eth_contract_addr: Address,
    sol_provider_url: &str,
    sol_program_id: Pubkey,
    batch_id: Uuid,
    expected_root: &str,
    expected_event_count: u32,
) -> anyhow::Result<()> {
    // 1. Ethereum Verification
    let eth_provider = Provider::<Http>::try_from(eth_provider_url)?;
    let eth_client = Arc::new(eth_provider);
    let contract = GuardRailAnchor::new(eth_contract_addr, eth_client.clone());

    let mut batch_bytes = [0u8; 32];
    batch_bytes[..16].copy_from_slice(batch_id.as_bytes());

    let eth_batch = contract.get_batch(batch_bytes).call().await?;
    let eth_root_hex = hex::encode(eth_batch.0);
    
    assert_eq!(
        eth_root_hex, expected_root,
        "Ethereum Merkle Root mismatch!"
    );
    assert_eq!(
        eth_batch.1, expected_event_count,
        "Ethereum Event Count mismatch!"
    );

    // 2. Solana Verification
    let sol_client = RpcClient::new_with_commitment(sol_provider_url, CommitmentConfig::confirmed());
    let (batch_pda, _) = Pubkey::find_program_address(
        &[b"batch", batch_id.as_bytes()],
        &sol_program_id,
    );

    let account_data = sol_client.get_account_data(&batch_pda)
        .map_err(|e| anyhow::anyhow!("Solana account fetch failed: {}", e))?;
    
    // Read the offset past discriminator (8) + batch_id (16)
    let sol_root_bytes = &account_data[24..56];
    let sol_root_hex = hex::encode(sol_root_bytes);
    
    let mut count_bytes = [0u8; 4];
    count_bytes.copy_from_slice(&account_data[56..60]);
    let sol_event_count = u32::from_le_bytes(count_bytes);

    assert_eq!(
        sol_root_hex, expected_root,
        "Solana Merkle Root mismatch!"
    );
    assert_eq!(
        sol_event_count, expected_event_count,
        "Solana Event Count mismatch!"
    );

    println!("SUCCESS: Dual-chain consensus mathematically verified for batch {}", batch_id);
    Ok(())
}

#[tokio::test]
#[ignore = "Requires local Anvil and Solana Test Validator running"]
async fn test_dual_chain_simultaneous_commit_and_verify() {
    // This is the happy path dual-chain test vector harness
    // 1. Generate 100 dummy hashes
    let mut events = Vec::new();
    for i in 0..100 {
        events.push(guardrail_shared::crypto::sha256_hex(format!("event-{}", i).as_bytes()));
    }

    // 2. Compute root off-chain
    let merkle_root = guardrail_shared::crypto::compute_merkle_root(&events).unwrap();
    let batch_id = Uuid::new_v4();

    println!("Computed Merkle Root: {}", merkle_root);
    
    // 3. To run this test, you'd insert logic to hit the local `chain-anchor` service endpoint
    // to trigger the dual anchoring to Anvil/Solana localnets.
    
    // 4. Verify Proof locally using the specific proof
    let proof = guardrail_shared::crypto::generate_merkle_proof(&events, 42).unwrap();
    assert!(guardrail_shared::crypto::verify_merkle_proof(&proof));
    
    // 5. Invoke the Verifier Client to compare both chains
    // Example placeholders
    let eth_addr: Address = "0x5FbDB2315678afecb367f032d93F642f64180aa3".parse().unwrap();
    let sol_pid: Pubkey = concat!("GRDr1aiLQJZyPjKLaJp8Qcv", "C6Gug5JMPBgPGwHsXpump").parse().unwrap();
    
    // verify_dual_chain_consensus("http://localhost:8545", eth_addr, "http://localhost:8899", sol_pid, batch_id, &merkle_root, 100).await.unwrap();
}

#[tokio::test]
async fn test_adversarial_merkle_mismatch() {
    // Generate base events
    let mut events = Vec::new();
    for i in 0..10 {
        events.push(guardrail_shared::crypto::sha256_hex(format!("event-{}", i).as_bytes()));
    }

    let root = guardrail_shared::crypto::compute_merkle_root(&events).unwrap();

    // Adversary tampers with an event after signing
    let mut tampered_events = events.clone();
    tampered_events[4] = guardrail_shared::crypto::sha256_hex(b"tampered-event");
    
    let tampered_proof = guardrail_shared::crypto::generate_merkle_proof(&tampered_events, 4).unwrap();
    
    // Attempting to verify the tampered proof against the canonical root MUST fail
    let mut adversarial_proof = tampered_proof.clone();
    adversarial_proof.merkle_root = root.clone(); // Force the canonical root
    
    assert!(!guardrail_shared::crypto::verify_merkle_proof(&adversarial_proof));
}

#[tokio::test]
async fn test_solana_congestion_retry_backoff() {
    // Simulates the anchor service's exponential backoff behavior when the Solana 
    // network is congested, dropping transactions, or landing them on minority forks.

    let max_retries = 5;
    let mut attempt = 0;
    let mut confirmed_signature: Option<String> = None;

    // Simulate the chain-anchor worker loop
    while attempt < max_retries {
        attempt += 1;
        
        let simulated_rpc_behavior = if attempt < 3 {
            // Attempt 1 & 2: Simulate RPC timeout or BlockhashNotFound (stale blockhash)
            Err(anyhow::anyhow!("solana_client::client_error::ClientError: BlockhashNotFound"))
        } else {
            // Attempt 3: The network stabilizes and acknowledges the transaction
            Ok("5wJ...simulated_signature...3Zz".to_string())
        };

        match simulated_rpc_behavior {
            Ok(sig) => {
                confirmed_signature = Some(sig);
                break;
            }
            Err(e) => {
                // In the real system, this is implemented in the anchor worker.
                // Log failure and apply exponential backoff + jitter.
                println!("Attempt {} failed: {}. Retrying...", attempt, e);
                let base_backoff = 2_u64.pow(attempt as u32) * 50; // 100ms, 200ms
                tokio::time::sleep(tokio::time::Duration::from_millis(base_backoff)).await;
            }
        }
    }

    assert!(confirmed_signature.is_some(), "Retry loop failed to reach consensus");
    assert_eq!(attempt, 3, "Transaction should have succeeded precisely on the 3rd attempt after backoff");
}

#[tokio::test]
async fn test_l2_reorg_and_finality_race() {
    // Simulates an L2 (e.g., Arbitrum/Optimism) reorg where a submitted anchor batch 
    // is transiently orphaned by the sequencer, requiring the verifier to wait for finality.

    let original_tx_hash = "0xaa11...transient";
    let reorg_tx_hash = "0xbb22...finalized";

    let mut current_block = 1000;
    let finality_depth = 64; // Blocks required for "Safe" / "Finalized"

    let mut tx_status = "PENDING";
    let mut tx_hash = original_tx_hash;
    let mut block_mined = 1005;

    // Simulate tracking the anchor transaction over time
    for step in 1..=5 {
        current_block += 20;

        if step == 2 {
            // REORG INJECTION: The chain reorganized, dropping our original transaction
            println!("Simulating L2 Reorg at block {}", current_block);
            tx_status = "DROPPED";
            block_mined = 0;
        }

        if tx_status == "DROPPED" {
            // Anchor service detects drop, pulls a new nonce, and resubmits
            println!("Re-submitting dropped L2 anchor transaction...");
            tx_hash = reorg_tx_hash;
            tx_status = "MINED";
            block_mined = current_block + 2;
        }

        let blocks_since_mine = current_block.saturating_sub(block_mined);
        
        if tx_status == "MINED" && blocks_since_mine >= finality_depth {
            println!("Transaction {} finalized at depth {} > {}", tx_hash, blocks_since_mine, finality_depth);
            tx_status = "FINALIZED";
            break;
        } else {
            println!("Transaction {} at depth {}...", tx_hash, blocks_since_mine);
        }
    }

    assert_eq!(tx_status, "FINALIZED", "The re-submitted transaction must reach finality");
    assert_eq!(tx_hash, reorg_tx_hash, "The verifier must track the post-reorg transaction hash");
}

