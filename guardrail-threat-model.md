## Assumption validation check-in

- GuardRail is internet-exposed through the API gateway and used for high-value agent-driven financial actions.
- Internal microservices are reachable only on trusted network paths and authenticate with shared HMAC headers.
- PostgreSQL is integrity-critical for identities, policy records, event logs, and anchor batch metadata.
- Solana Anchor program instructions are intended to be callable only by authority/approved anchors.
- Policy packs are authored by trusted operators, not arbitrary end users.

Open context questions:

1. Is this deployment single-tenant or multi-tenant today?
2. Are policy create/activate routes restricted to admin roles only in production?
3. What is the production anchor interval target for movement event commitments?

## Executive summary

The top risk themes are integrity compromise of policy/anchoring decisions, abuse of internal service trust, and policy bypass through crafted inputs. Highest-risk review areas are Solana instruction authorization in `contracts/solana/programs/guardrail/src/lib.rs`, internal service signing/verification in `backend/*/src/main.rs`, and policy decision surfaces in `backend/policy-engine/src/main.rs` with pack logic in `backend/policy-engine/policy-packs/*.rego`.

## Scope and assumptions

In scope:

- `backend/api-gateway/src/main.rs`
- `backend/identity-service/src/main.rs`
- `backend/policy-engine/src/main.rs`
- `backend/policy-engine/policy-packs/*.rego`
- `backend/movement-ledger/src/main.rs`
- `backend/chain-anchor/src/main.rs`
- `contracts/solana/programs/guardrail/src/lib.rs`
- `.github/workflows/security.yml`

Out of scope:

- Frontend UX issues and client-side security headers.
- Third-party cloud IAM posture not represented in repo config.
- Human operational controls not encoded in repo.

Assumptions:

- Secrets are provisioned securely in production and not shared externally.
- Gateway sits in front of internal services for user traffic.
- Database admins are trusted but may be compromised by an external attacker.

Open questions that materially affect ranking:

- Whether any internal service is directly internet-reachable.
- Whether admin actions (policy creation/activation, anchor trigger) require MFA.
- Whether multi-tenant isolation is required now or only later.

## System model

### Primary components

- API gateway for authentication, routing, and request mediation (`backend/api-gateway/src/main.rs`, `auth_middleware`, `authenticate_jwt`, `authenticate_api_key`).
- Identity service for identity + credentials lifecycle (`backend/identity-service/src/main.rs`, identity CRUD/credential routes).
- Policy engine for allow/deny/approval decisions and simulations (`backend/policy-engine/src/main.rs`, `/api/v1/check`, `/api/v1/policies/*`).
- Movement ledger for append-only event logging and Merkle proof APIs (`backend/movement-ledger/src/main.rs`, `create_event`, `verify_chain`).
- Chain anchor for periodic Ethereum/Solana commitments (`backend/chain-anchor/src/main.rs`, `create_and_anchor_batch`, `anchor_to_solana`, `anchor_to_ethereum`).
- Solana Anchor program for on-chain batch storage (`contracts/solana/programs/guardrail/src/lib.rs`, `store_batch`, `authorize_anchor`, `pause`).

### Data flows and trust boundaries

- Internet client -> API Gateway
  - Data: credentials, JWTs, API keys, action payloads.
  - Channel: HTTPS.
  - Security guarantees: JWT/API-key auth + middleware checks (`backend/api-gateway/src/main.rs`, `auth_middleware`).
  - Validation: typed request parsing and route-level handling.
- API Gateway -> Internal services
  - Data: proxied JSON and internal auth headers.
  - Channel: HTTP internal network.
  - Security guarantees: HMAC-style `X-Service-*` signatures + timestamp checks (`guardrail_shared::verify_service_request_signature`, used in `backend/policy-engine/src/main.rs`, `backend/identity-service/src/main.rs`, `backend/movement-ledger/src/main.rs`, `backend/chain-anchor/src/main.rs`).
  - Validation: signature freshness and shared-secret match.
- Internal services -> PostgreSQL
  - Data: identities, policy code, movement events, anchor batches.
  - Channel: SQL.
  - Security guarantees: app-level authz assumptions, SQLx typed queries.
  - Validation: schema/enum constraints and query bindings.
- Policy engine -> Rego runtime
  - Data: normalized identity/action/context input.
  - Channel: in-process evaluation (`regorus` path, optional Wasmtime path).
  - Security guarantees: deterministic rules, deny/approval precedence in app logic.
  - Validation: policy parse/load checks and input normalization (`normalize_identity_for_policy`).
- Chain anchor -> Ethereum/Solana
  - Data: Merkle root, batch identifiers, event counts.
  - Channel: blockchain RPC transactions.
  - Security guarantees: signed tx by configured wallets, on-chain immutable storage.
  - Validation: root shape parsing and tx confirmation checks.
a

#### Diagram

```mermaid
flowchart LR
    Internet["Internet Clients"] --> Gateway["API Gateway"]
    Gateway --> Identity["Identity Service"]
    Gateway --> Policy["Policy Engine"]
    Gateway --> Ledger["Movement Ledger"]
    Gateway --> Anchor["Chain Anchor"]
    Identity --> Postgres["PostgreSQL"]
    Policy --> Postgres
    Policy --> Rego["Rego Packs"]
    Ledger --> Postgres
    Anchor --> Postgres
    Anchor --> Solana["Solana Program"]
    Anchor --> Ethereum["Ethereum Contract"]
```

## Assets and security objectives

| Asset | Why it matters | Security objective (C/I/A) |
|---|---|---|
| Service auth secret (`SERVICE_AUTH_SECRET`) | Forgery of internal requests enables privileged action spoofing | C, I |
| JWT/API key auth material | Direct access to protected policy/ledger endpoints | C, I |
| Policy source + activation state | Controls financial decision outcomes | I, A |
| Identity credentials (KYC/sanctions/trust) | Drives compliance and approval logic | C, I |
| Movement events + hash chain | Compliance/audit evidentiary record | I, A |
| Anchor batches and on-chain commitments | Tamper-evidence anchor of off-chain logs | I |
| Solana authority and anchor permissions | Determines who can commit on-chain batch state | I |

## Attacker model

### Capabilities

- Remote attacker can hit internet-facing gateway endpoints and replay malformed/high-volume requests.
- Attacker can craft adversarial action/context payloads to probe policy bypasses.
- Attacker can attempt credential stuffing/token theft and abuse leaked API keys/JWTs.
- If internal secrets are leaked, attacker can forge signed inter-service requests within timestamp skew.

### Non-capabilities

- Attacker cannot directly modify on-chain finalized state without controlling signing keys/program auth paths.
- Attacker cannot assume arbitrary host root access unless combined with infrastructure compromise.
- Attacker cannot alter code history in Git without maintainer compromise.

## Entry points and attack surfaces

| Surface | How reached | Trust boundary | Notes | Evidence (repo path / symbol) |
|---|---|---|---|---|
| Login endpoint | Public internet | Internet -> Gateway | Credential stuffing and brute force | `backend/api-gateway/src/main.rs` / `login` |
| Authenticated proxy endpoints (`/api/v1/*`) | JWT/API key | Internet -> Gateway -> services | Broad blast radius if token/key stolen | `backend/api-gateway/src/main.rs` / `protected_routes` |
| Policy create/activate/check | Gateway/internal | Gateway -> Policy | Core allow/deny integrity surface | `backend/policy-engine/src/main.rs` / `create_policy`, `activate_policy`, `check_action` |
| Movement event append/proof APIs | Gateway/internal | Gateway -> Ledger | Audit log integrity and replay signals | `backend/movement-ledger/src/main.rs` / `create_event`, `get_event_proof` |
| Manual anchor trigger/retry | Gateway/internal | Gateway -> Chain anchor | Could force/skip anchoring flow timing | `backend/chain-anchor/src/main.rs` / `trigger_anchor`, `retry_batch` |
| Solana `store_batch` instruction | On-chain tx | Chain anchor wallet -> Solana program | Signer/account constraint correctness critical | `contracts/solana/programs/guardrail/src/lib.rs` / `store_batch` |
| Internal service auth middleware | Internal HTTP | Gateway/service -> service | Shared-secret trust boundary for privileged calls | `backend/policy-engine/src/main.rs` / `internal_service_auth_middleware` |

## Top abuse paths

1. Credential stuffing -> successful login -> JWT issuance -> attacker performs policy activation/deactivation or privileged action routing.
2. API key leak -> attacker accesses protected routes -> submits malicious policy simulation/check requests at scale -> decision abuse or DoS.
3. Crafted identity/context payload -> policy edge case bypass -> action incorrectly allowed instead of requiring approval.
4. Service auth secret leakage -> forged `X-Service-*` signed request -> unauthorized internal event/policy operation.
5. Solana instruction auth weakness -> unauthorized signer anchors arbitrary batch state -> audit integrity confusion.
6. DB integrity compromise before anchoring -> attacker mutates movement records and related hashes -> downstream verification ambiguity until detection.
7. Anchor delay abuse -> attacker triggers operational failure path -> extends unanchored tamper window.

## Threat model table

| Threat ID | Threat source | Prerequisites | Threat action | Impact | Impacted assets | Existing controls (evidence) | Gaps | Recommended mitigations | Detection ideas | Likelihood | Impact severity | Priority |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| TM-001 | External attacker | Internet access + credential stuffing tooling | Brute-force login and reuse valid credentials | Unauthorized access to protected endpoints | JWTs, API keys, policy/ledger APIs | Auth middleware + auth attempt logs (`backend/api-gateway/src/main.rs`, `auth_middleware`, `tracing` auth events) | No explicit per-identity adaptive throttling/MFA evidence | Add per-user/IP adaptive rate limits and admin MFA for policy/anchor operations | Alert on login failure spikes and unusual successful login geos | medium | high | high |
| TM-002 | External attacker with leaked internal secret | Disclosure of `SERVICE_AUTH_SECRET` | Forge internal signed requests within skew window | Privileged internal action spoofing | Service auth secret, policy/ledger integrity | Signature + timestamp verification (`verify_service_request_signature` in policy/ledger/anchor services); strict non-dev secret checks | Shared secret model increases blast radius; rotation cadence not encoded | Move to per-service keys + rotation runbook + optional mTLS between services | Metric/alert on signature failures and unusual internal caller patterns | medium | high | high |
| TM-003 | External attacker / malicious operator input | Ability to submit crafted action/context payload | Exploit policy edge cases to bypass approvals/denies | Incorrect fund movement authorization decisions | Policy source/state, identity attributes | Identity normalization + explicit pack logic (`normalize_identity_for_policy`, `policy-packs/*.rego`) | Historically no enforced unit test/coverage gate for packs | Keep CI Rego lint/tests at >=90% and add schema validation at gateway before policy eval | Shadow-mode decision diffing across policy versions; approval/deny drift alerts | medium | high | high |
| TM-004 | On-chain attacker | Ability to submit Solana tx to program | Invoke `store_batch` with unauthorized signer path | Corrupt or spam on-chain anchoring records | Solana anchor integrity, audit trail trust | Program pause/authority management exists (`pause`, `authorize_anchor`) | `store_batch` authorization constraints need explicit review hardening | Enforce explicit `anchor == state.authority OR authorized_anchor present` constraint and add Anchor tests for unauthorized signer attempts | Alert on anchored events from unknown signer keys | medium | high | high |
| TM-005 | Insider or attacker with DB write path | DB compromise prior to anchoring | Modify movement events/hashes before commitment | Audit evidence tampering or replay uncertainty | Movement events, hash chain, anchor batches | Hash chaining + Merkle roots + on-chain anchoring (`backend/movement-ledger/src/main.rs`, `build_merkle_root`; `backend/chain-anchor/src/main.rs`) | Anchoring interval leaves pre-anchor tamper window | Reduce anchor interval, add immutable offsite log export, run periodic independent verify job | Alert on anchor lag and hash-chain verification failures | low | high | medium |
| TM-006 | External attacker | Authenticated access or leaked key | Flood expensive simulation/check endpoints with crafted payloads | Resource exhaustion / delayed policy decisions | Availability of policy + anchor services | Request body limits and bounded simulation steps (`backend/policy-engine/src/main.rs`, body bytes limit, `steps_per_agent` clamp) | No explicit tenant-aware quotas in evidence | Add per-endpoint quotas and strict timeout budgets for high-cost routes | p95 latency and saturation alerts on `/api/v1/check` and simulation routes | medium | medium | medium |
| TM-007 | Compromised Rogue Agent | Stolen LLM API keys / compromised prompt injection | Agent attempts to authorize transfers that bypass policies or steal assets | Policy bypass or asset drain | Policy outcomes, multi-sig overrides | Gateway authentication + Rego sanity checks | Complex LLM vectors may find logic flaws | Add strict bounded quotas, limit transaction velocity, force multi-sig | Monitor agent velocity and reject rates | high | high | high |
| TM-008 | Supply-Chain Attacker | Malicious dependency release | Code execution inside OPA or `solana-sdk` | Complete backend takeover | Whole system | `cargo deny`, `.github/dependabot.yml`, and runtime container hardening | Runtime sandboxing prevents FS access, but process is still vulnerable | Pin exact versions in lockfiles, regular `cargo audit`, CycloneDX SBOM validation | Unrecognized process spawns / rogue egress network traffic | low | critical | high |
| TM-009 | On-chain congestion/reorg | Solana hits TPS limit or forks | Merkle roots fail to confirm or are dropped via reorg | Orphaned event logs | Movement Ledger and Anchor records | Background retry loops in `chain-anchor` | Proof may be broken if external client views before finality | Client-side "wait for max confirmations" logic, fallback to EVM anchoring | Anchor lag metrics spiking | high | medium | medium |
| TM-010 | On-chain attacker | Ability to craft Solana account metas | Forge PDAs or bypass PDA signer checks during CPI / state mutation | Corrupt state or steal funds | Solana PDA integrity | Anchor `#[account(seeds = ..., bump)]` macro constraints | Edge cases if bumps are not strictly checked against canonical bumps | Enforce canonical bumps always, strict PDA derivation tests | Anomalous instruction failures indicating bump mismatch probes | medium | critical | high |

## Criticality calibration

Critical in this repo:

- Cross-tenant unauthorized fund movement authorization due policy bypass.
- Forged internal requests that can mutate policy/event integrity at scale.
- On-chain anchor corruption that undermines audit trust for production settlements.

High in this repo:

- Credential takeover leading to policy/admin operations.
- Solana signer/constraint mistakes enabling unauthorized anchoring.
- Integrity compromise of identity credentials affecting compliance outcomes.

Medium in this repo:

- Endpoint-level DoS causing delayed approvals/decisions.
- Partial log tamper windows prior to anchoring with eventual detection.
- Noisy auth abuse that is detectable and containable with rate limits.

Low in this repo:

- Non-sensitive metadata disclosure from health endpoints.
- Temporary CI-only security tooling failures without production exploitability.
- Operational misconfigurations with low blast radius and easy rollback.

## Focus paths for security review

| Path | Why it matters | Related Threat IDs |
|---|---|---|
| `backend/api-gateway/src/main.rs` | Primary auth boundary and routing chokepoint for all services | TM-001, TM-002, TM-006 |
| `backend/policy-engine/src/main.rs` | Decision integrity core and internal auth verification | TM-002, TM-003, TM-006 |
| `backend/policy-engine/policy-packs/` | Encodes compliance-critical deny/approval logic | TM-003 |
| `backend/movement-ledger/src/main.rs` | Append-only log, hash chain, and proof generation | TM-005 |
| `backend/chain-anchor/src/main.rs` | Off-chain to on-chain integrity bridge and retry/trigger controls | TM-004, TM-005, TM-006 |
| `contracts/solana/programs/guardrail/src/lib.rs` | On-chain authorization and anchoring invariants | TM-004 |
| `backend/shared/src/crypto.rs` | Shared signing primitives used for internal trust boundary | TM-002 |
| `.github/workflows/security.yml` | CI enforcement of audit/lint/fuzz/policy checks | TM-003 |
