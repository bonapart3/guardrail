# GuardRail - TODO

## Status: MVP Complete ✅

All core components implemented. Ready for testing and deployment.

---

## Completed ✅

### Phase 1: Foundation (Backend Core)

#### Shared Library ✅

- [x] Create `shared` crate with common types
- [x] Define core domain types (Identity, Policy, Event, etc.)
- [x] Implement error types and Result wrappers
- [x] Add crypto utilities (hashing)
- [x] API response types and pagination

#### Database Schema ✅

- [x] Design and implement migrations (SQLx)
- [x] All 11 core tables with relationships
- [x] Custom enum types
- [x] Indexes for query optimization
- [x] Triggers for updated_at
- [x] Seed data for development

#### Identity Service ✅

- [x] Full CRUD handlers for identities
- [x] Credential binding/unbinding
- [x] Key/wallet binding
- [x] Pagination and search
- [x] Error handling

#### Policy Engine ✅

- [x] Integrate `regorus` (Rust Rego evaluator)
- [x] Policy CRUD handlers
- [x] Policy versioning logic
- [x] `check_action` endpoint implementation
- [x] Policy simulation endpoint
- [x] Hot-reload of active policies

#### Movement Ledger ✅

- [x] Event sourcing infrastructure
- [x] Hash-chaining implementation
- [x] Append-only insert logic
- [x] Event query handlers (filtered, paginated)
- [x] Merkle proof generation
- [x] Chain verification endpoint
- [x] Export functionality

#### API Gateway ✅

- [x] JWT authentication middleware
- [x] API key authentication middleware
- [x] Request routing to services
- [x] Health check endpoint
- [x] CORS handling
- [x] Gateway rate limiting middleware
- [x] Auth attempt audit logging

### Security Hardening (Core) ✅

- [x] Service-to-service auth middleware for internal APIs
- [x] Internal request signing and verification (HMAC + timestamp)
- [x] Backend container non-root runtime users
- [x] Compose runtime hardening (`read_only`, `cap_drop`, `no-new-privileges`, resource limits)

### Phase 2: Blockchain Integration ✅

#### Chain Anchor Service ✅

- [x] Merkle tree builder
- [x] Batch creation logic
- [x] Ethereum L2 integration (ethers-rs)
- [x] Solana integration (solana-sdk)
- [x] Proof generation endpoint
- [x] Scheduled anchor job
- [x] Manual trigger endpoint
- [x] Retry mechanism for failed batches

#### Smart Contracts ✅

- [x] Ethereum: `GuardRailAnchor.sol`
- [x] Solana: `guardrail-anchor` program

### Phase 3: Admin Console ✅

#### Foundation ✅

- [x] Next.js 14 project setup
- [x] Tailwind CSS configuration
- [x] shadcn/ui installation and theming
- [x] API client setup
- [x] Layout and navigation

#### Dashboard ✅

- [x] Metrics cards
- [x] Recent events feed
- [x] Event distribution chart
- [x] Quick actions

#### Identity Management ✅

- [x] Identity list view (data table)
- [x] Create identity form
- [x] Credential management UI

#### Policy Builder ✅

- [x] Policy list view
- [x] Monaco Rego editor
- [x] Policy simulation panel
- [x] Activate/deactivate controls

#### Audit Log ✅

- [x] Event timeline view
- [x] Advanced filters

#### Settings ✅

- [x] Organization settings
- [x] API key management

### Phase 4: SDKs ✅

#### TypeScript SDK ✅

- [x] GuardRailClient class
- [x] All core methods
- [x] Type definitions
- [x] Error handling

#### Python SDK ✅

- [x] GuardRailClient class
- [x] All core methods
- [x] Type hints
- [x] Error handling

### Phase 5: Infrastructure & DevOps ✅

- [x] Docker Compose for local dev
- [x] Dockerfile for Rust services
- [x] Dockerfile for Next.js
- [x] Quick-start scripts
- [x] Environment variable management
- [x] CI/CD pipeline (GitHub Actions)

---

## In Progress 🔄

### Testing

- [ ] Unit tests for backend services
- [ ] Integration tests
- [ ] E2E tests for frontend
- [ ] Contract tests (Foundry, Anchor)

### Documentation

- [ ] OpenAPI spec generation
- [ ] SDK README and examples
- [ ] Deployment guide

### Security Audit Prep Sprint (0-$500 First Pass)

- [x] Add Rego policy-pack unit tests for bypass scenarios (KYC tiers, sanctions, agent vs human, trust score, custody flows).
- [x] Add OPA/Rego lint + coverage gate script (`scripts/security/run_rego_policy_checks.sh`).
- [x] Add CI job for Rego lint/tests and static-analysis inventory (`cargo-geiger`) in `.github/workflows/security.yml`.
- [x] Add repository-grounded threat model draft (`guardrail-threat-model.md`).
- [x] Add executable self-audit script (`scripts/security/run_self_audit.sh`).
- [ ] Run full self-audit in a network-enabled environment and archive results under `docs/`.
- [x] Complete manual Solana signer/CPI/account-constraint review checklist for `contracts/solana/programs/guardrail/src/lib.rs`.
- [ ] Run devnet shadow-mode comparison (human vs agent paths) and capture drift report.
- [ ] Launch community pre-audit bounty ($200-$500 equivalent) with focused scope and triage SLA.
- [ ] Send focused Phase 1 quote requests to Zellic, Sec3, and Halborn.

### Production Route Execution (from `guardrail_production_route.docx`)

- [x] C-01 Remove raw secret (`x-service-auth`) transmission from internal service requests.
- [x] C-02 Derive `approved_by` from authenticated identity instead of caller-supplied payload.
- [x] C-03 Replace gateway in-memory-only rate limiting with Redis-backed shared limiter (bounded fallback retained).
- [x] C-04 Remove write-lock requirement from policy evaluation hot path (`/api/v1/check`).
- [x] C-05 Remove hardcoded debug logging defaults in compose runtime.
- [ ] H-01 Raise critical-path automated test coverage to target threshold.
- [x] H-02 Add frontend container runtime hardening (`read_only`, drop caps, no-new-privileges, non-root).
- [x] H-03 Evaluate and tighten `0.0.0.0` bind posture for internal services.
- [x] H-04 Stop recording only newest active policy in `/check` decision records.
- [x] H-05 Migrate from init-only DB setup to migration-tracked schema workflow.
- [x] M-01 Extend Redis integration beyond gateway to other intended service flows.
- [x] M-02 Implement refresh-token/session rotation flow for API auth.
- [x] M-03 Add idempotency-key support for `/api/v1/check`.

---

## Backlog 📋

### Near-term

- [ ] Per-service dynamic rate limiting (gateway-level limiting already enforced)
- [ ] Email notifications for approvals
- [ ] Slack integration
- [ ] Role management UI
- [ ] User management UI
- [ ] Webhook configuration UI
- [ ] Cloud secret manager runtime integration + secret rotation automation
- [ ] SIEM/IDS/health monitoring rollout

### Future

- [ ] Advanced analytics dashboard
- [ ] Anomaly detection on movement patterns
- [ ] Multi-org support
- [ ] Custom branding per org
- [ ] Audit log retention policies
- [ ] Data export for compliance
- [ ] SOC 2 compliance documentation
- [ ] Performance benchmarking suite
