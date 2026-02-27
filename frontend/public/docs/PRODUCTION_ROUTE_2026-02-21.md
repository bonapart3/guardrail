# GuardRail Production Route (Rebased to Current Code)

Date: 2026-02-21
Source: `c:\Users\tyler\Desktop\guardrail_production_route.docx`
Scope: Status map of the listed C/H/M findings against current repository state.

## Status Board

| ID | Finding | Status | Evidence |
|---|---|---|---|
| C-01 | Raw secret transmitted as header value | Closed | Gateway no longer sends `x-service-auth` (`backend/api-gateway/src/main.rs:817`); internal services now validate timestamp + HMAC signature only (`backend/policy-engine/src/main.rs:379`, `backend/identity-service/src/main.rs:112`, `backend/movement-ledger/src/main.rs:347`, `backend/chain-anchor/src/main.rs:767`). |
| C-02 | Approval actor is caller-supplied | Closed | Policy approval endpoints now derive approver identity from gateway-propagated auth header (`backend/policy-engine/src/main.rs:947`, `backend/policy-engine/src/main.rs:967`, `backend/policy-engine/src/main.rs:1086`), not request body field. |
| C-03 | In-memory rate limiter leak + no horizontal scaling | Closed | API gateway rate limiter now uses Redis when `REDIS_URL` is set, with bounded in-memory fallback (`backend/api-gateway/src/main.rs:66`, `backend/api-gateway/src/main.rs:93`, `backend/api-gateway/src/main.rs:122`). |
| C-04 | Policy engine write-lock on every `/check` | Closed | Policy evaluation no longer mutates shared engine state (`backend/policy-engine/src/main.rs:97`, `backend/policy-engine/src/main.rs:110`); `/check` now uses read lock (`backend/policy-engine/src/main.rs:713`). |
| C-05 | `RUST_LOG=debug` hardcoded in Compose | Closed | Compose now defaults to `RUST_LOG=${RUST_LOG:-info}` for backend services (`infrastructure/docker-compose.yml:64`, `infrastructure/docker-compose.yml:101`, `infrastructure/docker-compose.yml:140`, `infrastructure/docker-compose.yml:176`, `infrastructure/docker-compose.yml:219`). |
| H-01 | Zero test coverage on critical path | Open | Some tests exist, but broad critical-path coverage target is not yet met. |
| H-02 | Frontend container missing hardening | Closed | Frontend service now runs with `user`, `read_only`, `tmpfs`, `cap_drop: [ALL]`, and `no-new-privileges` (`infrastructure/docker-compose.yml:245`). |
| H-03 | Internal service ports bound to `0.0.0.0` in containers | Closed | Internal services now use configurable bind hosts with loopback-safe defaults (`SERVICE_BIND_HOST`, default `127.0.0.1`) in service code (`backend/identity-service/src/main.rs`, `backend/policy-engine/src/main.rs`, `backend/movement-ledger/src/main.rs`, `backend/chain-anchor/src/main.rs`); Compose sets explicit bind host values for container networking (`infrastructure/docker-compose.yml`). |
| H-04 | `/check` records only newest active policy | Closed | `/check` now snapshots all active policies and persists full provenance in `policy_decision_evaluations` (`backend/policy-engine/src/main.rs:721`); schema added in `scripts/init.sql` and `supabase/migrations/20260221000200_policy_decision_evaluations.sql`. |
| H-05 | DB has `init.sql` only; no migration tooling | Closed | Repository has migration tooling/files under `supabase/migrations` (`supabase/migrations/20260219000100_guardrail_schema.sql`). |
| M-01 | Redis not wired into Rust services | Closed | Redis is now used beyond gateway: policy-engine `/api/v1/check` idempotency lookups/writes use Redis as a distributed cache with DB fallback/source-of-truth (`backend/policy-engine/src/main.rs`), in addition to gateway rate limiting. |
| M-02 | JWT expiry 24h without refresh token flow | Closed | API gateway now issues refresh tokens at login, supports one-time refresh-token rotation via `POST /api/v1/auth/refresh`, and explicit revocation via `POST /api/v1/auth/logout` (`backend/api-gateway/src/main.rs`); backing schema added in `scripts/init.sql` and `supabase/migrations/20260221000400_auth_refresh_tokens.sql`. |
| M-03 | No idempotency key on `/check` | Closed | `/api/v1/check` now supports `Idempotency-Key` caching with request-hash conflict protection (`backend/policy-engine/src/main.rs:642`), backed by `check_action_idempotency` schema (`scripts/init.sql` and `supabase/migrations/20260221000300_check_action_idempotency.sql`). |

## Changes Applied in This Pass

1. Removed raw-secret header dependency from internal auth flow and standardized on signed request verification.
2. Bound approval actor attribution to authenticated user identity propagated by gateway.
3. Reworked gateway rate limiting to Redis-first with bounded in-memory fallback.
4. Removed shared write-lock requirement on policy evaluation path.
5. Switched default Compose runtime log level from debug to info.
6. Added full per-decision policy provenance (`policy_decision_evaluations`) for multi-policy checks.
7. Added `/api/v1/check` idempotency-key persistence with payload-hash conflict checks.
8. Added refresh-token session rotation flow (`/api/v1/auth/refresh` + `/api/v1/auth/logout`) with DB-backed token revocation/rotation.
9. Tightened service bind posture by making bind host explicit/configurable (`SERVICE_BIND_HOST` and `API_GATEWAY_BIND_HOST`) with safer non-container defaults.
10. Extended Redis usage into policy-engine idempotency caching (distributed cache + persistent DB fallback).

## Validation Performed

1. `SQLX_OFFLINE=true cargo check --workspace --all-targets` (pass).
2. `SQLX_OFFLINE=true cargo clippy -p api-gateway -p policy-engine -p identity-service -p movement-ledger -p chain-anchor --all-targets -- -D warnings` (pass).
3. `cargo test -p guardrail-shared` (pass).
4. `docker compose -f infrastructure/docker-compose.yml config -q` (pass).
5. `DATABASE_URL=postgres://guardrail:guardrail_dev@localhost:5432/guardrail cargo sqlx prepare --check --workspace -- --all-targets` in `backend/` (pass; warning about potentially unused `.sqlx` entries).
6. `DATABASE_URL=postgres://guardrail:guardrail_dev@localhost:5432/guardrail cargo sqlx prepare --check --workspace -- --all-targets` in repo root (pass; warning about potentially unused `.sqlx` entries).
