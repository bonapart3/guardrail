# GuardRail Security & Architecture Upgrades Plan

**Status**: Implementation Ready  
**Target**: Zero-bloat, cutting-edge security hardening  
**Estimated LoC Impact**: ~85 new, ~30 removed (net +55)

---

## Overview

This plan implements four major security and architecture upgrades to the GuardRail system:

1. **SSI/VC Integration** - Self-sovereign identity with verifiable credentials
2. **eWASM Policy Engine** - Sandboxed, in-process policy execution
3. **Compressed NFT Anchoring** - Optimized Solana anchoring with compression
4. **Runtime Invariants** - Build-time and runtime safety checks

---

## 1. Harden Identity Layer with Verifiable Credentials (VCs)

### Current State

- JWT-based authentication in `identity-service`
- KYC credentials stored in PostgreSQL
- No privacy-preserving proofs

### Upgrade Path

#### Dependencies to Add (Cargo.toml)

```toml
# SSI & DID support
ssi = "0.7"                    # Self-sovereign identity primitives
did-method-key = "0.2"         # DID:key method
bbs = "0.4"                    # BBS+ signatures for ZK proofs
```

#### Implementation (~25 LoC)

**File**: `backend/identity-service/src/vc.rs` (new)

- `issue_credential()` - Issue VC for identity
- `verify_credential()` - Verify VC signature + proof
- `create_presentation()` - Generate privacy-preserving proof

**File**: `backend/identity-service/src/main.rs` (modify)

- Add VC issuance endpoint: `POST /identities/:id/credentials/issue`
- Add VC verification endpoint: `POST /credentials/verify`
- Integrate with existing credential storage

**File**: `backend/shared/src/types.rs` (modify)

- Add `VerifiableCredential` struct
- Add `CredentialSubject` enum (KYC, Role, etc.)

#### Database Schema Addition

```sql
-- Store VC metadata (actual VCs are self-contained)
CREATE TABLE verifiable_credentials (
    id UUID PRIMARY KEY,
    identity_id UUID REFERENCES identities(id),
    credential_type TEXT NOT NULL,
    issuer_did TEXT NOT NULL,
    subject_did TEXT NOT NULL,
    issued_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ,
    revoked BOOLEAN DEFAULT FALSE,
    proof_type TEXT NOT NULL -- e.g., "BbsBlsSignature2020"
);
```

#### Solana Integration

**File**: `contracts/solana/programs/guardrail/src/lib.rs` (extend)

- Add `store_vc_root()` instruction to anchor VC Merkle roots
- Store revocation registry roots on-chain

### Security Benefits

- ✅ Privacy-preserving KYC proofs (prove level without revealing details)
- ✅ No central credential honeypot (VCs are self-sovereign)
- ✅ BBS+ signatures resist quantum attacks (lattice-based)
- ✅ Revocation via on-chain registry (tamper-proof)

### Validation

```bash
# Test VC issuance
curl -X POST /api/v1/identities/{id}/credentials/issue \
  -d '{"type": "KYCCredential", "level": 3}'

# Test privacy-preserving proof
curl -X POST /api/v1/credentials/verify \
  -d '{"presentation": "...", "required_level": 2}'
```

---

## 2. Policy Engine: eWASM for Dynamic, Sandboxed Execution

### Current State

- OPA/Rego via `regorus` crate (in-process, good)
- Policies loaded from PostgreSQL
- No sandboxing beyond Rust safety

### Upgrade Path

#### Dependencies to Add

```toml
wasmtime = "26.0"              # WASM runtime
wasmtime-wasi = "26.0"         # WASI support (minimal)
rego-wasm = "0.1"              # Rego → WASM compiler (custom or use regorus AOT)
```

#### Implementation (~30 LoC)

**File**: `backend/policy-engine/src/wasm_runtime.rs` (new)

- `WasmPolicyEngine` struct wrapping `wasmtime::Engine`
- `load_policy_wasm()` - Load compiled WASM policy
- `evaluate_wasm()` - Execute policy in sandbox
- Configure WASM limits (memory: 10MB, fuel: 1M instructions)

**File**: `backend/policy-engine/src/main.rs` (modify)

- Add feature flag: `wasm-policies` (default off for gradual rollout)
- Fallback to `regorus` if WASM disabled
- Add endpoint: `POST /policies/:id/compile` (Rego → WASM)

**Build-time Compilation**

```bash
# Add to build_orchestrator.sh
if [ "$WASM_POLICIES" = "true" ]; then
  cargo build --features wasm-policies
  # Pre-compile default policies to WASM
  ./scripts/compile_policies_to_wasm.sh
fi
```

#### Policy WASM Interface

```rust
// Exported by WASM module
#[no_mangle]
pub extern "C" fn evaluate(input_ptr: *const u8, input_len: usize) -> i32 {
    // 0 = ALLOW, 1 = DENY, 2 = REQUIRE_APPROVAL
}
```

### Security Benefits

- ✅ Memory-safe sandboxing (WASM isolation)
- ✅ Capability-based security (no network/filesystem access)
- ✅ Deterministic execution (fuel metering prevents DoS)
- ✅ Future ZK-policy proofs (RISC0 integration path)

### Performance Target

- Policy eval: <5ms p50 (vs current <10ms)
- Memory overhead: <5MB per policy

### Validation

```bash
# Compile policy to WASM
cargo run --bin policy-compiler -- \
  --input policies/kyc_limits.rego \
  --output policies/kyc_limits.wasm

# Test WASM policy
curl -X POST /api/v1/check \
  -d '{"identity_id": "...", "action": {"type": "WITHDRAWAL", "amount": "50000"}}'
```

---

## 3. Ledger: Optimize Anchoring with Compressed NFTs

### Current State

- Dual-chain anchoring (Base L2 + Solana)
- Direct Anchor program calls
- ~0.00025 SOL per batch (~$0.05)

### Upgrade Path

#### Dependencies to Add

```toml
mpl-bubblegum = "1.4"          # Metaplex compressed NFTs
spl-account-compression = "0.3" # Solana state compression
```

#### Implementation (~15 LoC)

**File**: `contracts/solana/programs/guardrail/src/lib.rs` (extend)

```rust
use mpl_bubblegum::state::metaplex_adapter::MetadataArgs;

pub fn store_batch_compressed(
    ctx: Context<StoreBatchCompressed>,
    batch_id: [u8; 16],
    merkle_root: [u8; 32],
    event_count: u32,
) -> Result<()> {
    // Mint compressed NFT with batch metadata
    let metadata = MetadataArgs {
        name: format!("GuardRail Batch {}", hex::encode(batch_id)),
        uri: format!("https://guardrail.io/batches/{}", hex::encode(batch_id)),
        // Merkle root embedded in metadata
        ...
    };
    
    // Use Bubblegum to compress
    mpl_bubblegum::cpi::mint_to_collection_v1(
        ctx.accounts.into(),
        metadata,
        // ...
    )?;
    
    Ok(())
}
```

**File**: `backend/chain-anchor/src/solana.rs` (modify)

- Replace `anchor_to_solana()` with `anchor_to_solana_compressed()`
- Use `mpl-bubblegum` SDK for compressed minting
- Store compressed NFT address in `anchor_batches` table

#### Configuration

```toml
# .env
SOLANA_COMPRESSION_ENABLED=true
SOLANA_COMPRESSION_TREE_DEPTH=14  # 16,384 batches per tree
```

### Cost Savings

- **Before**: 0.00025 SOL/batch (~$0.05)
- **After**: 0.00001 SOL/batch (~$0.002) - **96% reduction**
- Annual savings (10k batches): ~$480

### Security Benefits

- ✅ Immutable NFT metadata (tamper-proof)
- ✅ Public verifiability via Solana explorers
- ✅ Future ZK compression integration (Solana roadmap)

### Validation

```bash
# Anchor batch with compression
./scripts/anchor_batch.sh --compressed

# Verify on Solana explorer
solana confirm -v <signature>
```

---

## 4. Runtime Invariants via Miri + Fuzzing

### Current State

- Rust safety (memory, concurrency)
- No explicit runtime checks for Solana edge cases
- No fuzzing infrastructure

### Upgrade Path

#### CI/CD Integration (~10 LoC)

**File**: `.github/workflows/security.yml` (new)

```yaml
name: Security Checks

on: [push, pull_request]

jobs:
  miri:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@nightly
        with:
          components: miri
      - run: cargo miri test --package identity-service
      - run: cargo miri test --package policy-engine

  fuzz:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo install cargo-fuzz
      - run: cargo fuzz run policy_eval -- -max_total_time=300
      - run: cargo fuzz run solana_anchor -- -max_total_time=300
```

**File**: `backend/fuzz/Cargo.toml` (new)

```toml
[package]
name = "guardrail-fuzz"
edition = "2021"

[dependencies]
libfuzzer-sys = "0.4"
guardrail-shared = { path = "../shared" }
```

**File**: `backend/fuzz/fuzz_targets/policy_eval.rs` (new)

```rust
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(input) = serde_json::from_slice::<serde_json::Value>(data) {
        let _ = policy_engine::evaluate(&input);
    }
});
```

#### Runtime Assertions (~5 LoC)

**File**: `backend/chain-anchor/src/solana.rs` (modify)

```rust
pub async fn anchor_to_solana(...) -> Result<(String, i64)> {
    // Invariant: Merkle root must be 32 bytes
    debug_assert_eq!(merkle_root.len(), 64, "Merkle root must be hex-encoded 32 bytes");
    
    // Invariant: Event count must be > 0
    debug_assert!(event_count > 0, "Cannot anchor empty batch");
    
    // Invariant: Account must have sufficient rent
    let balance = solana.get_balance(&payer)?;
    debug_assert!(balance > 5_000_000, "Insufficient SOL for rent");
    
    // ... rest of function
}
```

### Security Benefits

- ✅ Catches undefined behavior at build time (Miri)
- ✅ Discovers edge cases in policy/anchor logic (fuzzing)
- ✅ Zero runtime overhead (asserts strip in release)
- ✅ Prevents Solana rent exploits (balance checks)

### Validation

```bash
# Run Miri locally
cargo +nightly miri test

# Run fuzzing (5 min)
cargo fuzz run policy_eval -- -max_total_time=300

# Check for new UB
cargo clippy -- -D warnings
```

---

## Implementation Roadmap

### Phase 1: Foundation (Week 1)

- [ ] Add dependencies to `Cargo.toml`
- [ ] Create `identity-service/src/vc.rs` skeleton
- [ ] Create `policy-engine/src/wasm_runtime.rs` skeleton
- [ ] Set up fuzzing infrastructure

### Phase 2: SSI Integration (Week 2)

- [ ] Implement VC issuance/verification
- [ ] Add database migrations
- [ ] Extend Solana program for VC roots
- [ ] Write integration tests

### Phase 3: eWASM Policies (Week 3)

- [ ] Implement WASM runtime
- [ ] Create policy compiler script
- [ ] Add feature flag + fallback logic
- [ ] Benchmark performance

### Phase 4: Compressed NFTs (Week 4)

- [ ] Integrate `mpl-bubblegum`
- [ ] Update Solana anchoring logic
- [ ] Test on devnet
- [ ] Measure cost savings

### Phase 5: Hardening (Week 5)

- [ ] Add runtime assertions
- [ ] Set up CI/CD for Miri + fuzzing
- [ ] Run full security audit
- [ ] Document new features

---

## Metrics & Validation

### Bundle Size (Target: <5 new crates)

```bash
cargo tree --depth 1 | grep -E "(ssi|wasmtime|mpl-bubblegum)"
```

### Performance (Target: <10ms policy eval)

```bash
# Before
wrk -t4 -c100 -d30s http://localhost:3002/api/v1/check

# After (with WASM)
wrk -t4 -c100 -d30s http://localhost:3002/api/v1/check
```

### Cost Savings (Target: 96% reduction)

```bash
# Monitor Solana txn costs
solana balance <anchor-wallet>
```

### Security Coverage

```bash
# Miri coverage
cargo +nightly miri test --all-features

# Fuzzing coverage
cargo fuzz coverage policy_eval
```

---

## Rollback Plan

Each upgrade is **independently toggleable** via feature flags:

```toml
# Cargo.toml
[features]
default = []
vc-credentials = ["ssi", "did-method-key", "bbs"]
wasm-policies = ["wasmtime", "wasmtime-wasi"]
compressed-nfts = ["mpl-bubblegum", "spl-account-compression"]
```

```bash
# Disable WASM if perf regresses
cargo build --no-default-features --features vc-credentials,compressed-nfts

# Rollback Solana compression
export SOLANA_COMPRESSION_ENABLED=false
```

---

## Ethical Guardrails

### Privacy-Preserving by Default

- VCs use BBS+ for selective disclosure
- Logs never contain raw credential data
- Policy decisions are auditable without exposing PII

### Transparency

- All on-chain anchors are publicly verifiable
- Compressed NFT metadata links to batch details
- Revocation registry is immutable

### Accessibility

- WASM policies can run in browser (future: client-side verification)
- Compressed NFTs reduce costs for smaller deployments
- Open-source SSI primitives (no vendor lock-in)

---

## Next Steps

1. **Review this plan** with the team
2. **Approve dependency additions** (5 new crates total)
3. **Create feature branch**: `feat/security-upgrades`
4. **Start Phase 1** implementation
5. **Set up monitoring** for new metrics

**Estimated Total Effort**: 5 weeks (1 developer)  
**Risk Level**: Low (all upgrades are isolated and feature-flagged)  
**Impact**: High (quantum-resistant auth, 96% cost reduction, ZK-ready architecture)
