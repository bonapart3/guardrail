# Security Overview

GuardRail's security posture spans five layers: network, application, policy engine, identity/credentials, and chain anchoring. This document consolidates all implemented measures, deployment checklists, testing methodology, and audit findings.

---

## Implemented Security Measures

### Network & Infrastructure

- [x] All internal services bound to `127.0.0.1` (localhost only)
- [x] Database (Postgres) not exposed to public internet
- [x] Cache (Redis) not exposed to public internet
- [x] OPA / Policy Agent not exposed to public internet
- [x] Internal microservices (ports 3001-3004) not exposed
- [x] CORS restricted to explicit allowlist (guardraild)

### Application Security

- [x] JWT authentication on all API endpoints
- [x] API key authentication (alternative)
- [x] Cryptographically secure JWT secret (256-bit)
- [x] Cryptographically secure NextAuth secret (256-bit)
- [x] Service-to-service authentication secret generated
- [x] Passwords hashed with Argon2
- [x] Secrets stored in `.env` (not committed to git)

### Policy Engine

- [x] In-process Rego evaluation via `regorus` (no external OPA sidecar)
- [x] Optional in-process WASM via Wasmtime (`POLICY_WASM_PATH`)
  - Fuel cap: 5 million instructions
  - Zero host functions (no filesystem/network access)
  - Input memory wipe after evaluation
  - Automatic fallback to regorus if WASM fails
- [x] Policy hot-reload from database
- [x] Policy simulation endpoint for safe testing

### Identity & Credentials

- [x] BBS+ Verifiable Credentials for privacy-preserving KYC
- [x] Selective disclosure via Verifiable Presentations
- [x] `POST /identities/:id/credentials/policy-attributes` with optional VP
- [x] Per-agent identities distinguish human vs AI-initiated actions
- [x] Kill switch and freeze capabilities per identity/wallet/asset

### Chain Anchoring & Audit

- [x] Append-only, hash-chained event ledger
- [x] Merkle proof generation for individual events
- [x] `POST /api/v1/anchors/verify-proof` API
- [x] Offline CLI: `chain-anchor verify-proof --event-hash <HASH> --merkle-root <ROOT> --proof '<JSON>'`
- [x] Solana anchoring (default); Base (optional, off by default)

---

## Production Deployment Checklist

### Before Launch

- [ ] **Docker: non-root user** — Add `user: "1000:1000"` to services
- [ ] **Docker: read-only rootfs** — `read_only: true` with `tmpfs: [/tmp]`
- [ ] **Docker: drop capabilities** — `cap_drop: [ALL]`, add only `NET_BIND_SERVICE`
- [ ] **Docker: resource limits** — `cpus: '0.5'`, `memory: 512M`
- [ ] **Service-to-service auth** — API Gateway `X-Service-Auth` header; internal services validate against `SERVICE_AUTH_SECRET`
- [ ] **Request signing** — Sign withdrawal/transfer requests with HMAC nonce
- [ ] **Audit logging** — Log all auth attempts, policy decisions, anchoring events to SIEM
- [ ] **Secret management** — Migrate to cloud secret manager (Vault / AWS / GCP)
- [ ] **Secret rotation** — JWT secrets every 90 days, DB passwords every 30 days

### Critical Gaps (If Not Addressed)

| Gap | Risk | Mitigation |
|-----|------|------------|
| Service-to-service auth | Bypass gateway → full access | Shared secret validation |
| Database encryption at rest | Disk compromise → data readable | PostgreSQL encryption or encrypted volumes |
| TLS/HTTPS not enforced internally | MITM between services | mTLS or HTTPS load balancer |

---

## Security Testing

### Miri (Memory Safety)

Detects undefined behavior: use-after-free, buffer overflows, data races, uninitialized memory.

```bash
rustup +nightly component add miri
cargo +nightly miri test --package identity-service
cargo +nightly miri test --package policy-engine
```

### Fuzzing (Crash Discovery)

Three fuzz targets in `backend/fuzz/`:

| Target | What It Tests | Command |
|--------|---------------|---------|
| `policy_eval` | Policy evaluation with random JSON | `cargo fuzz run policy_eval -- -max_total_time=300` |
| `solana_anchor` | Batch anchoring with random bytes | `cargo fuzz run solana_anchor -- -max_total_time=300` |
| `vc_verification` | VC verification with malformed creds | `cargo fuzz run vc_verification -- -max_total_time=300` |

### Security Scanners

```bash
python security/agents/code_scanner.py .
python security/agents/config_inspector.py .
python security/validate_security.py
```

### CI/CD Integration

All security checks run automatically on every PR via GitHub Actions:

1. Miri — undefined behavior (fails build if found)
2. Fuzzing — 5 minutes per target (uploads crash artifacts)
3. Clippy — lint-level security warnings
4. `cargo audit` — dependency vulnerability scanning

---

## Audit Findings (2026-02-11)

| ID | Severity | Finding | Status |
|----|----------|---------|--------|
| F1 | High | CORS wide open on API gateway (`allow_origin(Any)`) | ✅ Fixed |
| F2 | High | Policy engine CORS permissive | ✅ Fixed |
| F3 | Medium | Auth token in `localStorage` (XSS risk) | ⚠️ Noted (HttpOnly cookies recommended) |
| F4 | Medium | Missing CSP / security headers on console | ⚠️ Noted (CSP rollout recommended) |

---

## Compliance Considerations

| Framework | Status | Notes |
|-----------|--------|-------|
| **SOC 2 Type II** | ✅ Access controls, encryption in transit | ⚠️ Needs encryption at rest, SIEM |
| **GDPR** | ✅ User data deletion (soft delete) | ⚠️ Needs data export, consent management |
| **PCI DSS** | ✅ Strong crypto (Argon2, 256-bit) | ⚠️ Needs network segmentation, vulnerability scanning |

---

**Last Updated:** 2026-02-17
**Archived docs:** See `docs/archive/` for historical security planning, progress logs, and the original audit report.
