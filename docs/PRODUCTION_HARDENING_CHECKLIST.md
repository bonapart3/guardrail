# GuardRail Production Hardening Checklist

Last Updated: 2026-02-21
Owner: GuardRail Core Team (AI + Human)
Primary Goal: Production-grade policy control for AI agents handling real funds.

## How We Use This Every Session
1. Read this file first.
2. Update `Last Updated` date and checkboxes.
3. Pick top 1-3 unchecked items from the current phase.
4. Implement + validate with required gates.
5. Record outcomes in the session log at the bottom.

## Production Gate (Must Be Green)
Run these before any production cut:

```bash
# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Feature matrix
cargo check -p policy-engine --features wasm-policies --no-default-features
cargo check -p identity-service --features vc-credentials --no-default-features
cargo check -p chain-anchor --features compressed-nfts --no-default-features

# Frontend
cd frontend
npm run lint
npm run type-check
npm run build
```

## Already Landed (Recent)
- [x] BBS+ VC signing/verification path repaired and compiling (`backend/identity-service/src/vc.rs`).
- [x] Presentation proof verification integrated in policy-attributes flow (`backend/identity-service/src/main.rs`).
- [x] Solana compressed anchoring path implemented with SPL append + fallback (`backend/chain-anchor/src/main.rs`).
- [x] On-chain trust-score API and SDK integration (`backend/chain-anchor/src/main.rs`, `sdk/typescript/src/index.ts`, `sdk/python/guardrail_sdk/__init__.py`).
- [x] CI/workspace paths fixed to run from actual repo root (`.github/workflows/ci.yml`, `.github/workflows/security.yml`).
- [x] Compose/scripts aligned to `infrastructure/docker-compose.yml`.
- [x] Service-to-service authentication middleware implemented across internal services.
- [x] HMAC request signing (`X-Service-Signature` + timestamp) implemented for internal service calls.
- [x] API gateway authentication attempt logging implemented (JWT/API key outcomes).
- [x] Backend container hardening implemented (non-root runtime users, read-only root FS, dropped capabilities, no-new-privileges, CPU/memory limits).

## Phase 1: Immediate Foundations (1-2 weeks)

### 1) Dependency Hygiene & Supply Chain
- [x] Add `cargo audit` gate to CI as required (not optional).
- [x] Add `cargo deny` with committed `deny.toml` (licenses + advisories).
- [x] Generate SBOM artifact in CI (`cyclonedx-rust-cargo` or `cargo sbom`).
- [x] Add Dependabot config for Rust/Node/GitHub Actions (`.github/dependabot.yml`).
- [ ] Define policy for emergency dependency patch rollout (SLA + owner).

### 2) Secrets & Key Management
- [x] Remove all production fallbacks for secrets (for example `JWT_SECRET` default in `backend/api-gateway/src/main.rs`).
- [x] Enforce "fail startup if default/dev secret in non-dev mode".
- [x] Add secrets manager integration plan (Vault/Azure Key Vault/AWS SSM) in `docs/DEPLOYMENT.md`.
- [ ] Ensure no plaintext secrets in repo `.env` for production profiles.
- [ ] Add key rotation runbook and checklist.

### 3) Testing Pyramid
- [ ] Add integration tests for full flow: identity -> policy -> ledger -> anchor.
- [ ] Add property-based tests for policy input edge cases (proptest).
- [ ] Expand smoke tests to include trust-score endpoints and VP flow.
- [ ] Add chaos tests for DB/Redis outages and partial network failure.
- [ ] Add coverage reporting (target >=90% in `backend/shared`, `backend/policy-engine`, `backend/chain-anchor`).
- [x] Add per-policy Rego unit tests + lint/format checks with CI coverage threshold (see `scripts/security/run_rego_policy_checks.sh`).

### 4) Solana Program Hardening
- [ ] Complete/validate account constraints in Anchor program (`contracts/solana/programs/guardrail/src/lib.rs`).
- [ ] Validate PDA signer checks for all privileged instructions.
- [ ] Add CPI guard review and unauthorized CPI attempts in tests.
- [ ] Add Trident setup and fuzz invariants for critical instructions.
- [ ] Verify compressed path against real tree authority and on-chain events.

## Phase 2: Runtime Isolation & Service Hardening (3-6 weeks)

### 5) WASM Isolation
- [ ] Add epoch-based interruption for Wasmtime timeouts.
- [ ] Add dedicated per-request sandbox limits for memory/fuel.
- [ ] Add separate fuzz target for WASM loader/module parsing path.

### 6) API/Network Hardening
- [ ] Enforce strict CORS by environment (already wired, now lock production values).
- [ ] Add mTLS plan for internal service traffic.
- [ ] Add per-identity and per-endpoint dynamic rate limits (Redis-backed).
- [ ] Add token lifetime/rotation policy for internal and external auth.

### 7) Observability
- [ ] Add structured, schema-stable logs for all services.
- [ ] Ensure no PII leakage in logs/events.
- [ ] Add high-risk alerting (deny spikes, approval spikes, anchor failures).
- [ ] Add tamper-evident log shipping/integrity verification docs.

## Phase 3: Audit-Grade Assurance (6-12 weeks)

### 8) Internal Red Team
- [ ] Run adversarial simulations for policy bypass attempts.
- [ ] Run forged-event and ledger-tamper attempts against verification paths.
- [ ] Require zero critical findings before external audit kickoff.

### 9) External Audit
- [ ] Freeze release candidate branch.
- [ ] Scope full backend + Solana + EVM contracts.
- [ ] Complete fix round for all High/Critical findings.
- [ ] Publish sanitized audit summary in `SECURITY_OVERVIEW.md`.
- [ ] Complete focused phase-1 audit intake package (self-audit report + threat model + scope doc) for external firms.

### 10) Advanced Verification
- [ ] Evaluate Kani/Prusti for selected critical Rust invariants.
- [ ] Define post-quantum migration strategy for signature/identity layer.
- [ ] Create long-term cryptographic agility plan.

## Quick-Win Checklist
- [ ] Add/refresh `SECURITY.md` disclosure policy and contacts.
- [x] Add explicit README production status banner.
- [ ] Add CI badge section showing current gate health.
- [ ] Add "not for mainnet funds until audit complete" warning in docs.

## Open Operational Gaps (Current)
- [ ] Foundry installed and contract tests run locally.
- [ ] Anchor CLI installed and Solana contract tests run locally.
- [ ] Base Sepolia trust-score contract deployed and smoke-tested.
- [ ] Solana compressed tree configured + smoke-tested with real signer.

## Workspace Topology Note (Nested Repo)
- Canonical Git root is now `c:\Users\tyler\Desktop\guardrail`.
- Legacy nested folder `guardrail/` is treated as backup and ignored in root `.gitignore`.
- Action item:
  - [x] Decide canonical repo root.
  - [x] Migrate `.git` to root.
  - [ ] Remove/archival-plan for nested backup folder once fully validated.

### Session 2026-02-20
- Focus: Supply-chain gates, production secret enforcement, repo hygiene.
- Completed:
  - Added `deny.toml` and integrated `cargo-deny` check in CI security workflow.
  - Added CycloneDX SBOM generation/upload in CI (`cargo-cyclonedx`).
  - Added `.github/dependabot.yml` for Cargo/NPM/GitHub Actions updates.
  - Enforced strict JWT secret validation in non-dev runtime (`backend/api-gateway/src/main.rs`).
  - Added secrets manager deployment guidance and updated `.env.example` for `APP_ENV`.
  - Fixed README quick-start block and expanded `.gitignore` for local artifacts.
- Validation run:
  - `cargo deny check bans sources` (pass).
  - `cargo deny check advisories bans sources` (fail; known dependency advisories still open).
  - `cargo cyclonedx --format json --all-features --target all --override-filename sbom.cdx` (pass).
- New risks found:
  - RustSec advisories remain in transitive dependencies (notably Wasmtime, legacy SSI/BBS chain, ring/rsa paths).
- Next 1-3 tasks:
  - Upgrade/replace vulnerable transitive stacks (Wasmtime and SSI/BBS dependency path).
  - Define emergency dependency patch SLA + ownership policy.
  - Add integration test coverage for end-to-end identity->policy->ledger->anchor flow.

### Session 2026-02-21
- Focus: Inter-service auth hardening and runtime container hardening.
- Completed:
  - Added shared service-to-service auth verification middleware in internal services.
  - Added HMAC request signing and timestamp validation for internal service requests.
  - Added API gateway auth attempt audit logging.
  - Hardened backend service containers with non-root users and runtime restrictions.
- Validation run:
  - `cargo fmt --all -- --check` (pass).
  - `docker compose -f infrastructure/docker-compose.yml config` (pass).
- New risks found:
  - Secret manager runtime integration and automated rotation remain open.
  - SIEM/IDS/monitoring stack is still not fully implemented.
- Next 1-3 tasks:
  - Implement production secret manager wiring for runtime secrets retrieval.
  - Add key/secret rotation runbook with operational ownership.
  - Add monitoring + SIEM pipeline and high-risk alerts.

### Session 2026-02-21 (Audit Prep Addendum)
- Focus: Low-cost self-audit hardening before paid external review.
- Completed:
  - Added policy-pack Rego unit tests for sanctions, withdrawal tiers, agent guardrails, trust-score, flash-loan, and custody flows.
  - Added `scripts/security/run_rego_policy_checks.sh` and `scripts/security/run_self_audit.sh`.
  - Extended `.github/workflows/security.yml` with OPA + Regal policy checks and cargo-geiger artifact generation.
  - Added repository threat model draft (`guardrail-threat-model.md`).
- Validation run:
  - `cargo clippy --workspace --all-targets -- -D warnings` (fail in local environment due SQLx DB/offline cache issues + unused imports).
  - `cargo audit` (blocked in sandbox by network + advisory DB lock/write restrictions).
  - `cargo deny -L error check advisories bans sources` (blocked in sandbox by offline index resolution).
- New risks found:
  - SQLx compile-time query checks are not currently runnable in a clean offline/local environment.
  - Solana `store_batch` authorization path needs explicit manual signer/constraint review before audit.
- Next 1-3 tasks:
  - Run self-audit script in a network-enabled CI/dev environment and capture signed evidence.
  - Resolve SQLx offline-cache or CI DB provisioning so clippy/audit gates are reproducible.
  - Complete targeted signer/CPI review for the Solana Anchor program.

## Session Log Template
Copy and append each work session:

```md
### Session YYYY-MM-DD
- Focus:
- Completed:
- Validation run:
- New risks found:
- Next 1-3 tasks:
```
