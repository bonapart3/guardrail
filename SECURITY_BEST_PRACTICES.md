# Security Best Practices Guide (Summary)

This file is a summary and communication guide.

Canonical status tracker: `docs/PRODUCTION_HARDENING_CHECKLIST.md`.

## Implemented Controls Snapshot (2026-02-21)

### Network and Access Controls

- Internal services are bound to localhost where applicable in local Compose.
- API gateway enforces JWT/API key authentication and gateway-level rate limiting.
- CORS permissive defaults were removed from internal services.

### Service-to-Service Security

- Shared service-to-service auth middleware is implemented across internal services.
- Internal requests are signed with HMAC (`X-Service-Signature` + timestamp) and verified server-side.
- Spoofable service auth headers are stripped before internal proxying.

### Runtime Hardening

- Backend services run as non-root (`10001:10001`) in Docker images and Compose.
- Backend services use `read_only` root filesystems with `tmpfs` for `/tmp`.
- Backend services drop Linux capabilities (`cap_drop: [ALL]`) and set `no-new-privileges`.
- Backend services define CPU and memory limits/reservations in Compose.

### Auditability

- Authentication attempt outcomes are logged at the API gateway.
- Policy decision and anchoring events are logged/persisted in backend flows.

## Remaining Production Gaps (Tracked Canonically)

- Cloud secret manager runtime integration (Vault/Key Vault/SSM).
- Secret rotation automation and operational runbook ownership.
- IDS deployment and runtime intrusion detection coverage.
- SIEM log shipping and alerting workflow.
- Metrics/health monitoring stack and high-risk alerting.

## Critical Gaps to Close Before Public Launch

1. Encryption at rest for database and backing volumes.
2. Strong transport security posture for production traffic (TLS/mTLS architecture).
3. Monitoring and incident response maturity (SIEM + IDS + alerting).

## Process Rules

1. Update `docs/PRODUCTION_HARDENING_CHECKLIST.md` first for status changes.
2. Keep this file concise and aligned as an executive summary.
3. Treat `SECURITY_HARDENING.md` as historical context, not the source of truth.

---

**Last Updated:** 2026-02-21
**Security Level:** Pre-production hardening in progress
**Recommended Action:** Complete secrets manager/rotation and monitoring+SIEM rollout before public launch
