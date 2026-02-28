# Security Hardening Notes (Historical Snapshot)

This file is retained for historical context only.

Canonical hardening status and action tracking now live in:
`docs/PRODUCTION_HARDENING_CHECKLIST.md`

## Historical Baseline That Was Landed

- Localhost-only port binding for internal local-development services.
- Internal-service CORS hardening (no permissive defaults).
- Cryptographically strong JWT/NextAuth secrets generated for secure environments.
- Security validation helper scripts:
  - `security/validate_security.py`
  - `security/agents/code_scanner.py`
  - `security/agents/config_inspector.py`

## Current Source of Truth

Use the canonical checklist for:

- Service-to-service auth and request-signing status.
- Container hardening status (non-root/read-only/capability/resource controls).
- Remaining gaps (secret manager integration, rotation, IDS/SIEM/monitoring).
- Session-by-session hardening logs.

## Validation Commands (Legacy Reference)

```bash
python security/validate_security.py
python security/agents/code_scanner.py .
python security/agents/config_inspector.py .
```

---

**Superseded By:** `docs/PRODUCTION_HARDENING_CHECKLIST.md`
**Last Updated:** 2026-02-21
