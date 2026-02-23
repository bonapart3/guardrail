# GuardRail Security Audit Request & Handoff

**Date**: February 23, 2026
**Target**: Zellic / Sec3 / Trail of Bits / OtterSec / Halborn
**Project**: GuardRail - Tamper-evident, AI-agentic policy enforcement & movement ledger with dual-chain anchoring.

## 1. Overview & Pre-Production Status

GuardRail is a high-throughput, low-latency rules engine that enforces policies (via Rego/WASM) on AI agents and human actors before financial actions are executed, while committing a mathematically verifiable hash-chain of all decisions to both Ethereum L2 and Solana.

**Important Note:** The engine is actively in development and contains a prominent pre-production warning in our README: **"Do not use with mainnet funds until a comprehensive external audit is complete."** You are that external audit.

## 2. Hardening Capstones & Fuzzing

Prior to this release, our internal security and infrastructure teams have executed a rigorous hardening cycle:

- **Rego & WASM Engine Fuzzing:** Our `policy-engine` is fully property-tested via `proptest` (256 cases/vector). It handles pathological JSON payloads, extreme algorithmic recursion depth, and numeric `i64::MAX`/`f64` boundaries. It leverages strict `WASM_FUEL_CAP` (5M compute limit) and epoch interruptions to gracefully degrade to a `GuardRailError::PolicyEvaluation` `Deny` state rather than locking or panicking.
- **Service-to-Service Cryptography:** We eliminated raw shared-secret passing. Internal services sign requests with HMAC-SHA256 (`x-service-signature` + `x-service-timestamp`).
- **Actor Context Cryptographic Binding:** We bind the caller's context (`uid`, `role`, `org`) directly into the HMAC payload, ensuring the `policy-engine` cannot be spoofed by the API gateway.
- **O(1) JWT Revocation & Stateless Auth:** Auth tokens are versioned in Redis. A compromised session is invalidated globally without waiting for natural expiration.
- **No-Write-Lock Evaluations:** Policy engine `/check` evaluations clone the global state under a read-lock, massively unblocking AI agent concurrency under high TPS load.
- **Idempotency & Replay Protection:** Core endpoints utilize idempotency-key deduping through Redis and database persistence.

## 3. Solana Anchor Hardening & Trident Invariants

Our Solana `store_batch` and state mechanics have been heavily fortified:

- Strict PDA Authority isolation (requiring explicitly initialized `AuthorizedAnchor`).
- Checked arithmetic guaranteeing strictly monotonically increasing `total_batches` and `total_events`.
- Trident fuzzing targets mapped out in `TRIDENT_FUZZING.md` defining our exact state transition invariants and access controls.

## 4. Requested Audit Scope & Priority

We ask that your team focuses their manual review and symbolic execution on the following critical trust pathways (in order of priority):

1. **Solana Anchoring Program (`contracts/solana`):** Validating PDA constraints, monotonic sequence enforcement, and authorization gating.
2. **Movement Ledger Integrity (`backend/movement-ledger`):** Cryptographic verification that the event hash-chain cannot be silently bifurcated or retroactively re-ordered.
3. **Policy Engine Evaluation (`backend/policy-engine`):** Sandboxing escapes, Rego parser manipulation, and lock poisoning attempts.
4. **Identity Binding & Auth (`backend/identity-service` & `backend/api-gateway`):** Actor impersonation or signature bypass.

All threat definitions, attack vectors, and dependency bills-of-materials are documented inside our `/docs/` repository (`AUDIT_HANDBOOK.md`, `guardrail-threat-model.md`).

We look forward to your findings and partnering to secure this infrastructure for the ecosystem.
