# Merkle Trees Explained

> Why GuardRail uses them and how they actually work.

## The Problem

You have 10,000 audit events. You anchored them to a blockchain. Now someone asks: *"Prove that event #7,432 was included in that anchor."*

**Bad answer**: Send all 10,000 events. Expensive, slow, defeats the purpose.

**Good answer**: Send a tiny proof (7 hashes) that mathematically proves event #7,432 was part of the batch. That's a Merkle proof.

---

## How It Works (Visual)

Start with 4 event hashes at the bottom. Pair them up, hash each pair, repeat until you get one root:

```
                    ROOT = H(AB + CD)
                   /                \
              H(AB)                  H(CD)
             /     \                /     \
         H(A)     H(B)         H(C)     H(D)
          |        |            |        |
        Event1   Event2      Event3   Event4
```

- `H(A)` = SHA-256 hash of Event 1's data
- `H(AB)` = SHA-256 hash of `H(A) + H(B)` concatenated
- `ROOT` = SHA-256 hash of `H(AB) + H(CD)` concatenated

The **root** is the single hash that represents ALL events. This is what gets written to the blockchain.

---

## What's a Merkle Proof?

To prove Event 3 is in the tree, you only need:

1. `H(D)` — Event 3's sibling
2. `H(AB)` — the other branch at the next level

With those 2 hashes + Event 3's own hash, anyone can reconstruct the root:

```
H(C)  +  H(D)  →  H(CD)
H(AB) +  H(CD) →  ROOT ✓ matches blockchain!
```

That's **2 hashes instead of 4 events**. For 10,000 events, you'd need ~13 hashes (log₂(10000) ≈ 13). That's the power — proof size grows logarithmically.

---

## Where This Lives in GuardRail

### `backend/shared/src/crypto.rs`

```rust
// Build the tree and get the root hash
pub fn compute_merkle_root(hashes: &[String]) -> Option<String>

// Generate a proof for a specific event
pub fn generate_merkle_proof(hashes: &[String], target_index: usize) -> Option<MerkleProof>

// Verify a proof against a root
pub fn verify_merkle_proof(proof: &MerkleProof) -> bool
```

### `backend/movement-ledger/src/main.rs`

```rust
// Same functions but slightly different signatures (used for anchoring batches)
pub fn build_merkle_root(event_hashes: &[String]) -> String
pub fn generate_merkle_proof(event_hashes: &[String], target_index: usize) -> Vec<ProofSibling>
pub fn verify_merkle_proof(event_hash: &str, proof: &[ProofSibling], root: &str) -> bool
```

### `backend/chain-anchor/src/main.rs`

The chain anchor service:

1. Collects unanchored events from the movement ledger
2. Builds a Merkle root from their hashes
3. Submits that root to Ethereum L2 and/or Solana
4. Tags those events as "anchored" with the batch ID

---

## Why This Matters for GuardRail

1. **Tamper evidence** — If anyone changes an event after anchoring, the Merkle root won't match what's on-chain
2. **Efficient verification** — Auditors can verify any single event without downloading the entire ledger
3. **Blockchain cost** — Instead of writing 10,000 entries on-chain ($$$), you write ONE root hash
4. **Legal proof** — The on-chain root is timestamped, immutable evidence that your audit log existed at that point in time

---

## Edge Cases the Code Handles

| Scenario | What Happens |
|----------|-------------|
| Empty list | Returns `None` (no root to compute) |
| 1 event | Root = that event's hash (no pairing needed) |
| Odd count (3, 5, 7...) | Last hash is duplicated to make pairs even |
| 128 events | 7 levels deep, proof is 7 hashes |
