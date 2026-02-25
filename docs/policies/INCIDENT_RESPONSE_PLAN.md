# Incident Response Plan (IRP)

**Document ID:** IRP-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Security Lead  
**Review Cadence:** Annually, and after every Sev-1/Sev-2 incident  
**Classification:** Internal  
**Parent Policy:** `policies/INFORMATION_SECURITY_POLICY.md`

---

## 1. Purpose

This Incident Response Plan defines the procedures for detecting, classifying, responding to, and recovering from security incidents affecting GuardRail systems, data, or services. It ensures a consistent, repeatable response that minimizes damage and preserves evidence.

## 2. Scope

This plan covers all security incidents affecting:

- GuardRail backend services (API Gateway, Identity Service, Policy Engine, Movement Ledger, Chain Anchor).
- Solana and Ethereum smart contracts and on-chain state.
- PostgreSQL and Redis data stores.
- CI/CD pipelines and development infrastructure.
- Credentials, secrets, and cryptographic material.
- Third-party service integrations (RPC endpoints, KYC providers).

## 3. Incident Classification

### 3.1 Severity Levels

| Severity | Definition | Examples | Response SLA |
|---|---|---|---|
| **Sev-1 (Critical)** | Active exploitation, data breach, key compromise, or complete service outage | Private key leaked; unauthorized on-chain transactions; database exfiltrated; all services down | Acknowledge: **15 min**; Contain: **1 hour**; Resolve: **4 hours** |
| **Sev-2 (High)** | Confirmed vulnerability being actively probed, partial service degradation, or credential compromise without confirmed exploitation | Leaked API key; brute-force attack in progress; single service unresponsive; policy bypass detected | Acknowledge: **1 hour**; Contain: **4 hours**; Resolve: **24 hours** |
| **Sev-3 (Medium)** | Potential vulnerability discovered, suspicious activity without confirmed impact, or non-critical service issues | Unusual login patterns; dependency CVE applicable to our code; intermittent errors | Acknowledge: **4 hours**; Investigate: **24 hours**; Resolve: **1 week** |
| **Sev-4 (Low)** | Informational security events, failed attack attempts, or minor misconfigurations | Blocked brute-force attempts; non-exploitable CVE in transitive dependency; minor config drift | Acknowledge: **1 business day**; Track: Next sprint |

### 3.2 Classification Decision Tree

```
Is there confirmed data loss or unauthorized access?
├── YES → Is a private key, signing key, or service auth secret compromised?
│   ├── YES → Sev-1
│   └── NO  → Is customer/identity data affected?
│       ├── YES → Sev-1
│       └── NO  → Sev-2
└── NO  → Is there active exploitation or probing?
    ├── YES → Sev-2
    └── NO  → Is there a confirmed applicable vulnerability?
        ├── YES → Sev-3
        └── NO  → Sev-4
```

## 4. Incident Response Team

| Role | Primary | Backup | Contact Method |
|---|---|---|---|
| **Incident Commander (IC)** | Security Lead | Engineering Lead | Signal / Secure channel |
| **Technical Lead** | On-Call Engineer | Senior Engineer | Signal / Secure channel |
| **Communications Lead** | Security Lead | — | Email / Signal |
| **Evidence Custodian** | Technical Lead | — | — |

> **Note:** Update this table with named individuals and verified contact information before going live.

## 5. Incident Response Phases

### Phase 1: Detection & Identification

**Sources of detection:**

- Automated monitoring alerts (Axiom, Sentry, infrastructure metrics)
- CI/CD security gate failures (cargo-audit, cargo-deny, Dependabot)
- External vulnerability disclosures via `SECURITY.md` channels
- Manual discovery during code review or operations
- Third-party notifications (cloud provider, RPC provider, auditor)

**Actions:**

1. **Verify** — Confirm the event is a genuine security incident, not a false positive.
2. **Classify** — Assign a severity level using the decision tree above.
3. **Log** — Create an incident record with:
   - Unique incident ID: `INC-YYYY-MM-DD-NNN`
   - Detection timestamp (UTC)
   - Detection source
   - Initial classification
   - Assigned Incident Commander
4. **Notify** — Alert the Incident Response Team per the severity SLA.

### Phase 2: Containment

**Immediate containment (short-term):**

| Scenario | Containment Action |
|---|---|
| **Service auth secret compromised** | Rotate `SERVICE_AUTH_SECRET` → rolling restart all services (see `KEY_ROTATION_RUNBOOK.md` §1) |
| **JWT secret compromised** | Rotate `JWT_SECRET` → revoke all refresh tokens → restart gateway (see `KEY_ROTATION_RUNBOOK.md` §2) |
| **Solana keypair compromised** | Invoke `pause` instruction on Solana program → rotate keys (see `KEY_ROTATION_RUNBOOK.md` §4) |
| **Database credentials compromised** | Rotate DB password → rolling restart (see `KEY_ROTATION_RUNBOOK.md` §3) |
| **API key leaked** | Revoke the specific API key in database → notify affected user |
| **Active DDoS** | Engage cloud provider DDoS protection; tighten rate limits at API gateway |
| **Malicious dependency detected** | Pin/revert the dependency; trigger emergency patch workflow (`EMERGENCY_PATCH_POLICY.md`) |
| **Policy bypass / integrity compromise** | Deactivate affected policy pack; pause agent operations if financial risk exists |

**Long-term containment:**

- Apply targeted patches or configuration changes to prevent re-exploitation.
- Increase monitoring granularity on the affected component.
- Preserve forensic evidence before making changes (see Phase 5).

### Phase 3: Eradication

1. **Root Cause Analysis** — Determine the root cause:
   - How did the attacker gain access?
   - What vulnerability was exploited?
   - What controls failed?
2. **Remove the threat** — Patch the vulnerability, remove malicious artifacts, close unauthorized access paths.
3. **Verify eradication** — Confirm the threat vector is fully closed:
   - Re-run security scanning tools (`cargo audit`, `cargo deny`, `run_self_audit.sh`).
   - Review logs to confirm no ongoing malicious activity.
   - If on-chain: verify no unauthorized transactions occurred after containment.

### Phase 4: Recovery

1. **Restore services** — Bring affected systems back online in a controlled manner:
   - Start with non-critical services, then critical services.
   - Monitor closely for 24-48 hours post-recovery.
2. **Verify integrity**:
   - Run hash chain verification on Movement Ledger: `GET /api/v1/ledger/verify-chain`
   - Verify on-chain anchors match off-chain Merkle roots.
   - Run full test suite: `cargo test --workspace`
3. **Re-enable operations**:
   - Unpause Solana program if paused.
   - Restore normal rate limits.
   - Notify affected users of service restoration.

### Phase 5: Evidence Preservation

> **Critical:** Evidence preservation must begin **before** containment actions that modify system state.

**Evidence to collect and preserve:**

| Evidence Type | Collection Method | Retention |
|---|---|---|
| Application logs | Export from Axiom/logging pipeline | 1 year minimum |
| Database audit logs | PostgreSQL `pg_stat_activity` snapshots + query logs | 1 year minimum |
| Network traffic logs | Cloud provider flow logs | 90 days minimum |
| Container state | `docker inspect` + `docker logs` snapshots | Until investigation completes |
| On-chain transaction history | Solana Explorer / Etherscan export | Permanent (on-chain) |
| Git history | Protected branches + signed commits | Permanent |
| CI/CD pipeline logs | GitHub Actions run logs | 90 days minimum |

**Chain of custody:**

- All evidence files must include SHA-256 checksums at time of collection.
- Evidence is stored in a dedicated, access-controlled location (not the production environment).
- Access to evidence is restricted to the Incident Response Team.
- All evidence access is logged.

### Phase 6: Post-Incident Review

**Timeline:** Conduct within 5 business days of incident closure.

**Post-mortem document template:**

```markdown
# Incident Post-Mortem: INC-YYYY-MM-DD-NNN

## Summary
- **Severity:** Sev-X
- **Duration:** HH:MM (detection to resolution)
- **Impact:** [description of impact to users, data, services]
- **Root Cause:** [1-2 sentence root cause]

## Timeline (UTC)
| Time | Event |
|---|---|
| HH:MM | Detection |
| HH:MM | Classification |
| HH:MM | Containment started |
| HH:MM | Root cause identified |
| HH:MM | Eradication completed |
| HH:MM | Services restored |
| HH:MM | Incident closed |

## Root Cause Analysis
[Detailed technical analysis]

## What Went Well
- [things that worked]

## What Didn't Go Well
- [things that need improvement]

## Action Items
| # | Action | Owner | Due Date | Status |
|---|---|---|---|---|
| 1 | | | | |

## Lessons Learned
[key takeaways for the team]
```

**Distribution:** Post-mortem is shared with all personnel. Sanitized summary is published externally if the incident affected external users.

## 6. Communications Plan

### Internal Communications

| Severity | Notification | Channel | Frequency |
|---|---|---|---|
| Sev-1 | All personnel | Secure channel (Signal) | Immediate + hourly updates |
| Sev-2 | Engineering team | Secure channel | Immediate + 4-hour updates |
| Sev-3 | Relevant team members | Team chat | Daily updates |
| Sev-4 | Tracked in sprint | Issue tracker | As needed |

### External Communications

| Audience | When | Who | Method |
|---|---|---|---|
| Affected users | After containment, before public disclosure | Communications Lead | Email / in-app notification |
| Regulatory bodies | If legally required (data breach) | Security Lead + Legal | Formal notification per jurisdiction |
| Public | After resolution, if warranted | Communications Lead | Blog post / security advisory |

**Rules:**

- No external communication before containment without IC approval.
- All external communications must be reviewed by Security Lead.
- Use factual, non-speculative language. Do not assign blame.
- Include: what happened, what we did, what users should do.

## 7. Testing and Exercises

| Exercise Type | Frequency | Description |
|---|---|---|
| **Tabletop exercise** | Biannually | Walk through a simulated incident scenario with the IRT |
| **Key rotation drill** | Annually | Execute a full key rotation cycle per `KEY_ROTATION_RUNBOOK.md` |
| **Red team / pen test** | Annually (post-production) | External assessment of attack surface |
| **Backup restoration test** | Quarterly | Verify database and configuration backup restoration |

Exercise outcomes are documented and deficiencies are tracked as action items.

## 8. Metrics

Track the following metrics over time to measure incident response maturity:

| Metric | Target |
|---|---|
| Mean Time to Detect (MTTD) | < 30 minutes (Sev-1/Sev-2) |
| Mean Time to Contain (MTTC) | < 1 hour (Sev-1), < 4 hours (Sev-2) |
| Mean Time to Resolve (MTTR) | < 4 hours (Sev-1), < 24 hours (Sev-2) |
| Post-mortem completion rate | 100% for Sev-1/Sev-2 |
| Action item closure rate | > 90% within deadline |

---

**Approved By:** _________________________ (Security Lead)  
**Date:** _________________________
