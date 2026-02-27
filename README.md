# GuardRail

Stop AI agents & bots from moving real money outside policy.

GuardRail is a drop-in approval and policy layer for automated trading systems and AI agents that move funds.

> Status: pre-production hardening. Do not route mainnet funds until external audit sign-off.

Every financial action becomes a policy-checked request that returns:

- ALLOW
- REQUIRE_APPROVAL
- DENY

with structured, human-readable reasons.

---

## The Problem

AI agents and trading bots can execute faster than humans.

If a bot:

- exceeds withdrawal limits
- sends funds to a new address
- violates KYC tier rules

you need enforcement before execution — not after.

---

## The Wedge

GuardRail focuses on one thing:

AI financial action approvals.

Not a full compliance suite.
Not a custody platform.
Not a blockchain product.

Just decision enforcement + audit trail.

---

## MVP Scope

- `/api/v1/check` endpoint
- OPA/Rego policy evaluation
- Human escalation routing (REQUIRE_APPROVAL)
- Append-only audit log
- TypeScript SDK + bot example

---

## Example Flow

1. Bot requests withdrawal
2. Bot calls GuardRail `/check`
3. GuardRail returns:
   - ALLOW → execute
   - REQUIRE_APPROVAL → queue human
   - DENY → halt + alert

---

## Quick Start

```bash
./scripts/start.sh --docker
./scripts/test.sh
./scripts/logs.sh
./scripts/stop.sh
```

## Production Hardening

Use `docs/PRODUCTION_HARDENING_CHECKLIST.md` as the canonical running checklist and session memory file.
Use `SECURITY_BEST_PRACTICES.md` as a summary and `SECURITY_HARDENING.md` as historical context.

---

## Audit Preparation

Start here: [docs/AUDIT_HANDBOOK.md](docs/AUDIT_HANDBOOK.md) – single entry point for auditors.
Threat model: [guardrail-threat-model.md](guardrail-threat-model.md)
Hardening status: [docs/PRODUCTION_HARDENING_CHECKLIST.md](docs/PRODUCTION_HARDENING_CHECKLIST.md)

## Testing Status

| Layer | Status |
|-------|--------|
| Backend unit tests | ✅ Core crypto, hash chain, Merkle, policy engine |
| Integration tests | ✅ Policy engine full-flow with testcontainers |
| Fuzz tests | ✅ proptest on policy engine inputs |
| Frontend E2E | ⚠️ Skeleton only |
| Contract tests | ⚠️ Needs expansion |
| Load/perf tests | ❌ Not yet implemented |
