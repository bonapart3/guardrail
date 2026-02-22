# GuardRail Production Route vs Codebase Comparison

Source document: `C:\Users\tyler\Desktop\guardrail_production_route.docx`  
Comparison date: February 21, 2026  
Scope: C-01..C-05, H-01..H-05, M-01..M-03, SOL, AUD

## Summary

| Status | Count |
|---|---:|
| Fixed | 9 |
| Partially fixed | 3 |
| Open | 1 |
| Not verifiable from code | 2 |
| Total | 15 |

## Per-item Comparison

| ID | Doc summary | Status | Evidence (file:line) | Notes |
|---|---|---|---|---|
| C-01 | Raw `SERVICE_AUTH_SECRET` sent over the wire | Fixed | `backend/api-gateway/src/main.rs:1038`, `backend/api-gateway/src/main.rs:1061`, `backend/api-gateway/src/main.rs:1062`, `backend/movement-ledger/src/main.rs:414`, `backend/chain-anchor/src/main.rs:833`, `backend/policy-engine/src/main.rs:456`, `backend/identity-service/src/main.rs:179` | Gateway strips `x-service-auth` and forwards only timestamp/signature headers. Internal services verify HMAC signature and do not reference `SERVICE_AUTH_HEADER`. |
| C-02 | `approved_by` comes from request body, not authenticated session | Partially fixed | `backend/policy-engine/src/main.rs:1241`, `backend/policy-engine/src/main.rs:1261`, `backend/policy-engine/src/main.rs:1270`, `backend/policy-engine/src/main.rs:1359`, `backend/policy-engine/src/main.rs:1518`, `backend/api-gateway/src/main.rs:978`, `backend/api-gateway/src/main.rs:981` | `approved_by` is derived from gateway-injected identity header and approval/reject now enforce role (`required_role` or `super_admin`). Remaining gap vs doc wording: acting-user headers are not cryptographically bound into the HMAC payload itself. |
| C-03 | In-memory rate limiter leak and no horizontal sharing | Fixed | `backend/api-gateway/src/main.rs:67`, `backend/api-gateway/src/main.rs:111`, `backend/api-gateway/src/main.rs:118`, `backend/api-gateway/src/main.rs:121`, `backend/api-gateway/src/main.rs:132`, `backend/api-gateway/src/main.rs:134`, `backend/api-gateway/src/main.rs:1509` | Redis-backed limiter exists with `INCR` + `EXPIRE`, and fallback map now evicts stale buckets and caps size. |
| C-04 | Policy eval takes write lock on each `/check` | Fixed | `backend/policy-engine/src/main.rs:975`, `backend/policy-engine/src/main.rs:99`, `backend/policy-engine/src/main.rs:113`, `backend/policy-engine/src/main.rs:535`, `backend/policy-engine/src/main.rs:1928` | `/check` now uses a read lock and evaluation clones engine state; write lock is used for policy load/reload paths, not normal checks. |
| C-05 | `RUST_LOG=debug` and missing production-safe structured logging | Partially fixed | `infrastructure/docker-compose.yml:65`, `infrastructure/docker-compose.yml:103`, `infrastructure/docker-compose.yml:143`, `infrastructure/docker-compose.yml:180`, `infrastructure/docker-compose.yml:225`, `backend/api-gateway/src/main.rs:1447`, `backend/identity-service/src/main.rs:775`, `backend/policy-engine/src/main.rs:2076`, `backend/movement-ledger/src/main.rs:1107`, `backend/chain-anchor/src/main.rs:1563`, `backend/api-gateway/src/main.rs:452`, `backend/api-gateway/src/main.rs:961` | Production/staging now use JSON logs, and API gateway auth logs switched from raw email to hashed fingerprints. Remaining gap: full PII-field audit across all services is not complete. |
| H-01 | No unit/integration tests for critical path | Open | `backend/shared/src/crypto.rs:271`, `backend/shared/src/crypto.rs:275`, `backend/identity-service/src/vc.rs:763`, `backend/policy-engine/src/wasm_runtime.rs:138` | Tests exist only in limited areas; no broad critical-path test pyramid is visible across service main flows. |
| H-02 | Frontend container missing hardening | Fixed | `infrastructure/docker-compose.yml:256`, `infrastructure/docker-compose.yml:257`, `infrastructure/docker-compose.yml:258`, `infrastructure/docker-compose.yml:260`, `infrastructure/docker-compose.yml:264`, `infrastructure/docker-compose.yml:265`, `frontend/Dockerfile:29`, `frontend/Dockerfile:30`, `frontend/Dockerfile:42` | Frontend now runs as non-root `10001:10001`, uses read-only FS, has `tmpfs` for `/tmp` and `/app/.next/cache`, and keeps cap-drop + no-new-privileges + resource limits. |
| H-03 | Internal service exposure (`0.0.0.0`) and network policy | Partially fixed | `infrastructure/docker-compose.yml:64`, `infrastructure/docker-compose.yml:102`, `infrastructure/docker-compose.yml:142`, `infrastructure/docker-compose.yml:179`, `infrastructure/docker-compose.yml:222`, `infrastructure/k8s/network-policies/internal-services.yaml:2`, `infrastructure/k8s/network-policies/internal-services.yaml:21`, `infrastructure/k8s/network-policies/internal-services.yaml:40`, `infrastructure/k8s/network-policies/internal-services.yaml:62` | NetworkPolicy manifests were added for internal services, but they are templates (no existing K8s deployment manifests in repo to prove label alignment/runtime enforcement). |
| H-04 | Decision attribution only records one policy | Fixed | `backend/policy-engine/src/main.rs:1035`, `backend/policy-engine/src/main.rs:1129`, `backend/policy-engine/src/main.rs:1153`, `backend/shared/src/types.rs:168`, `backend/shared/src/types.rs:183`, `scripts/init.sql:200`, `supabase/migrations/20260221000200_policy_decision_evaluations.sql:2` | Decision provenance is persisted in `policy_decision_evaluations` and now returned on API responses via `PolicyDecision.evaluated_policies`. |
| H-05 | No SQLx migration runtime/tooling path | Fixed | `backend/api-gateway/src/main.rs:1466`, `backend/identity-service/src/main.rs:800`, `backend/policy-engine/src/main.rs:2101`, `backend/movement-ledger/src/main.rs:1132`, `backend/chain-anchor/src/main.rs:1588`, `supabase/migrations/20260219000100_guardrail_schema.sql` | All backend services now run SQLx migrations at startup using `sqlx::migrate!(\"../../supabase/migrations\").run(&db)`. |
| M-01 | `REDIS_URL` declared but not wired | Fixed | `infrastructure/docker-compose.yml:96`, `infrastructure/docker-compose.yml:208`, `backend/api-gateway/src/main.rs:1529`, `backend/policy-engine/src/main.rs:2128` | Redis wiring remains where used (gateway + policy-engine), and unused `REDIS_URL` declarations were removed from other services in Compose. |
| M-02 | 24h JWT, no refresh/revocation flow | Fixed | `backend/api-gateway/src/main.rs:1307`, `backend/api-gateway/src/main.rs:558`, `backend/api-gateway/src/main.rs:577`, `backend/api-gateway/src/main.rs:517`, `backend/api-gateway/src/main.rs:706`, `backend/api-gateway/src/main.rs:1483`, `backend/api-gateway/src/main.rs:1486`, `.env.example:24` | Refresh + revocation flow exists, and access token default is now 1 hour (`JWT_EXPIRY_HOURS=1` by default). |
| M-03 | No idempotency on `/check` | Fixed | `backend/policy-engine/src/main.rs:271`, `backend/policy-engine/src/main.rs:661`, `backend/policy-engine/src/main.rs:804`, `backend/policy-engine/src/main.rs:829`, `backend/policy-engine/src/main.rs:856`, `scripts/init.sql:214`, `supabase/migrations/20260221000300_check_action_idempotency.sql:2` | Idempotency key handling exists (`idempotency-key` header), with Redis + DB-backed dedupe and TTL. |
| SOL | Solana account constraint validation and 24h fuzz assurance | Not verifiable from code | `docs/PRODUCTION_HARDENING_CHECKLIST.md:71`, `docs/PRODUCTION_HARDENING_CHECKLIST.md:75`, `docs/SELF_AUDIT_REPORT_2026-02-21.md:49` | This is a process and runtime verification requirement; static repo inspection cannot prove completion. |
| AUD | External third-party security audit sign-off | Not verifiable from code | `README.md:7`, `docs/PRODUCTION_HARDENING_CHECKLIST.md:102`, `docs/PRODUCTION_HARDENING_CHECKLIST.md:106`, `docs/PRODUCTION_HARDENING_CHECKLIST.md:108` | External audit completion/sign-off is outside source code and requires external evidence. |

## Doc vs Code Deltas

1. `C-02` is close but not fully complete against the original doc wording: acting-user headers are trusted from gateway and role-enforced, but not explicitly bound into the HMAC payload schema.
2. `C-05` is substantially improved (JSON logs + email hashing in gateway), but a full all-services PII field audit is still pending.
3. `H-03` now has NetworkPolicy manifests, but they are templates; runtime enforcement depends on deployment label alignment.
4. `H-01` remains the largest unresolved engineering gap (critical-path test depth/coverage).
