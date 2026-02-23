# GuardRail Audit Handbook

## Architecture Overview

GuardRail is a high-assurance policy engine designed to secure AI agent financial operations. It acts as an intercept layer between LLM agents and execution tools (e.g., blockchain RPCs, exchange APIs).

```mermaid
flowchart TD
    API[API Gateway] --> ID[Identity Service]
    API --> Pol[Policy Engine]
    API --> ML[Movement Ledger]
    API --> CA[Chain Anchor]
    ID --> DB[(PostgreSQL)]
    Pol --> DB
    Pol --> Rego[OPA/Rego]
    ML --> DB
    CA --> Eth[Ethereum L2]
    CA --> Sol[Solana Anchor]
```

## Scope

- **In-Scope:** All Rust services in `backend/`, Solana Anchor program in `contracts/solana/programs/guardrail/`, and Rego policies in `backend/policy-engine/policy-packs/`.
- **Out-of-Scope:** Next.js frontend, third-party Rust crates (except explicitly integrated OpenSSL/zeroize handling), cloud infrastructure configuration outside of this repo.

## Known Limitations & Accepted Risks

- **Shared HMAC Key:** Internal services currently rely on a shared HMAC secret. We accept this intra-VPC until mTLS/per-service keys are rolled out.
- **Wasmtime Sandbox Isolation:** Optional Wasmtime sandboxing does not yet enforce instruction counts/memory limits natively per invocation. Wait for next hardening phase.
- **Anchor Root Reorgs:** Temporary chain reorgs on Ethereum L2 or Solana may orphaned anchor roots. We rely on off-chain clients to wait for finality before treating an anchor as permanent.

## Test Coverage

- `cargo test --workspace` covers unit constraints, Rego eval paths, hashing, and state. Target coverage is >85%.
- Smoke tests exist for the Solana `store_batch` instructions.
- Solana program deployed to devnet at `[PROGRAM_ID]` – verifiable via `solana program show` + source matches via `anchor verify`.

## How to Verify On-Chain Proofs

1. Grab the `AnchorBatch` metadata from the Movement Ledger API: `GET /api/v1/ledger/proof/{event_hash}`
2. Construct the Merkle tree offline using the returned `proof_hashes`.
3. Read the `Root` on Solana Anchor PDA `batch_<batch_id>` or Ethereum `GuardRailAnchor` contract using `getBatch(batchId)`.
4. Ensure the calculated root perfectly matches the on-chain published root.
5. **Test Vector**: Simulate a root commit by taking predefined transactions, hashing them into a Merkle root, calling `store_batch`, and verifying the matching root off-chain.

## Policy Packs Demo

If you want to manually evaluate the Rego policies outside the Rust engine, you can use the OPA CLI:

```bash
# Example
opa eval -i input.json -d backend/policy-engine/policy-packs/sanctions.rego "data.guardrail.allow"
```
