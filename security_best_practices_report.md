# Security Best Practices Audit — GuardRail (2026-02-17)

## Executive Summary

We re-ran the security sweep after adding CORS hardening and Azure Postgres rollout prep. Critical browser-surface risks are reduced but not fully closed: auth tokens are still persisted in `localStorage`, and linting/build hygiene is blocked by ESLint config drift. Backend tests remain blocked on a `zeroize` dependency conflict; remediation is noted below. No known supply-chain vulns from `npm audit`; `cargo audit` is pending install.

## Findings

### F1 (Resolved → Monitor) – Gateway CORS allowlist

- **Location:** `backend/api-gateway/src/main.rs` CORS config uses `CORS_ALLOWED_ORIGINS` with sane defaults.
- **Action:** Keep the allowlist tight (`console.guardrail.dev`, `api.guardrail.dev`, local dev). Ensure env overrides are used per env.

### F2 (Resolved → Monitor) – Policy engine CORS

- **Location:** `backend/policy-engine/src/main.rs` (`CorsLayer` added with explicit origins/methods/headers).
- **Action:** Keep origins in sync with gateway; ensure Compose/env includes `CORS_ALLOWED_ORIGINS`.

### F3 (High, Open) – Auth token stored in `localStorage`

- **Location:** `frontend/lib/api.ts` (`localStorage.setItem/getItem('guardrail_token')`).
- **Risk:** Any XSS can exfiltrate bearer tokens (browser/extension scope). Current CSP reduces blast radius but doesn’t eliminate theft.
- **Remediation options:** Move to HttpOnly Secure SameSite cookies set by gateway/identity service; or short-lived in-memory access token + refresh rotation. Until then, keep CSP strict and avoid rendering untrusted HTML.

### F4 (Medium, Mitigated) – Security headers / CSP

- **Location:** `frontend/next.config.js` global `headers()` with CSP, COOP/CORP, Referrer-Policy, etc.
- **Status:** Present and reasonably strict. Review `connect-src` when adding new backends (Azure hosts) to avoid runtime breaks.

### F5 (Medium, Open) – Rust dependency resolution blocker

- **Symptom:** `cargo test` fails on `zeroize` version conflict between Solana stack (`<1.4`) and bbs/other deps (`1.8.x`).
- **Impact:** Tests/builds blocked; also prevents `cargo audit`.
- **Remediation:** Pin `zeroize` uniformly (e.g., add `zeroize = "1.3"` as a workspace dependency and update crates that require newer to compatible versions, or relax Solana stack to versions accepting 1.5+). Re-run `cargo update -p zeroize --precise 1.3.0` and re-test.

### F6 (Low, Open) – ESLint command unusable

- **Symptom:** `npx eslint .` fails with “Converting circular structure to JSON” due to `extends: ["next/core-web-vitals"]` on Next 16 (lint command removed).
- **Impact:** Linting can’t run; reduces catch of UI bugs/security lint rules.
- **Remediation:** Migrate to Flat ESLint config (`eslint.config.mjs`) or install `eslint-config-next` 15-compatible and run `next lint` via legacy binary. Short-term: run `tsc --noEmit` (already clean) and manual reviews.

### F7 (Info) – Dependency audit

- **NPM:** `npm audit --production` (frontend) → 0 vulnerabilities (2026-02-17).
- **Cargo:** `cargo audit` not run (tool install timeout); rerun after resolving `zeroize`.

## Recommendations (ordered)

1) Fix `zeroize` conflict so `cargo test`/`cargo audit` work; rerun full test matrix.
2) Plan token storage migration to HttpOnly cookies (gateway-issued) or in-memory tokens; keep CSP strict meanwhile.
3) Migrate ESLint to flat config or pin `eslint-config-next` compatible with Next 16 to restore linting.
4) After the above, rerun `cargo audit`, `npm audit`, and smoke tests before Azure cutover.

Report generated: 2026-02-17.
