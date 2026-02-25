# Business Continuity and Disaster Recovery Plan (BCP/DRP)

**Document ID:** BCP-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Engineering Lead  
**Review Cadence:** Annually, and after any Sev-1 incident or infrastructure change  
**Classification:** Internal  
**Parent Policy:** `policies/INFORMATION_SECURITY_POLICY.md`

---

## 1. Purpose

This plan ensures GuardRail can maintain or rapidly restore critical business functions and services following a disruptive event. It defines recovery objectives, responsibilities, and procedures for each system component.

## 2. Scope

This plan covers:

- All GuardRail production and staging environments.
- Backend microservices (API Gateway, Identity Service, Policy Engine, Movement Ledger, Chain Anchor).
- Data stores (PostgreSQL, Redis).
- Smart contracts (Solana Anchor program, Ethereum L2 contract).
- CI/CD infrastructure (GitHub Actions).
- External service dependencies (Solana RPC, Ethereum RPC, KYC providers).

## 3. Business Impact Analysis

### 3.1 Service Criticality

| Component | Criticality | Impact of Outage | Maximum Tolerable Downtime (MTD) |
|---|---|---|---|
| API Gateway | **Critical** | All external access blocked; agent operations cease | 1 hour |
| Policy Engine | **Critical** | No policy decisions possible; all agent actions blocked | 1 hour |
| Movement Ledger | **High** | Event logging paused; compliance gap accumulates | 4 hours |
| Chain Anchor | **High** | On-chain anchoring delayed; tamper-evidence window extends | 8 hours |
| Identity Service | **High** | No identity CRUD; dependent policy decisions may fallback | 4 hours |
| PostgreSQL | **Critical** | All services dependent; total platform outage | 30 minutes |
| Redis | **Medium** | Rate limiting, caching degraded; services still functional | 4 hours |
| Solana Program | **High** | Anchoring halted; off-chain events not committed on-chain | 24 hours (off-chain still operates) |
| Ethereum Contract | **Medium** | Dual-chain anchoring degraded to single-chain | 48 hours |

### 3.2 Recovery Objectives

| Component | RTO (Recovery Time Objective) | RPO (Recovery Point Objective) |
|---|---|---|
| PostgreSQL | 30 minutes | 1 hour (point-in-time recovery) |
| Backend Services | 1 hour | N/A (stateless; rebuild from image) |
| Redis | 4 hours | Tolerate total loss (cache rebuild) |
| CI/CD Pipeline | 4 hours | N/A (rebuild from repo) |
| Solana Program | 24 hours | N/A (immutable on-chain) |
| Ethereum Contract | 48 hours | N/A (immutable on-chain) |

## 4. Disaster Scenarios

### Scenario 1: Database Failure (PostgreSQL)

**Trigger:** Hardware failure, corruption, accidental deletion, or cloud provider outage.

**Impact:** Total platform outage — all services depend on PostgreSQL.

**Recovery Procedure:**

1. **Detect:** Database health checks fail (Docker `pg_isready` / cloud monitoring).
2. **Assess:** Determine if the issue is instance-level or data-level.
3. **Recover:**
   - *Managed cloud DB (Azure/AWS):*
     - Initiate point-in-time restore to the most recent healthy snapshot.
     - Update `DATABASE_URL` if the restored instance has a new endpoint.
     - Restart all backend services.
   - *Self-managed:*
     - Restore from the latest automated backup.
     - Apply WAL replay for point-in-time recovery.
     - Re-initialize schema if needed: `psql $DATABASE_URL -f scripts/init.sql`
     - Restart all backend services.
4. **Verify:**
   - Run hash chain integrity verification on Movement Ledger.
   - Verify identity and policy data consistency.
   - Run smoke tests: `bash scripts/smoke_decision.mjs`

### Scenario 2: Complete Infrastructure Failure

**Trigger:** Cloud region outage, catastrophic infrastructure failure, or ransomware.

**Impact:** Total platform outage.

**Recovery Procedure:**

1. **Activate:** Incident Commander declares BCP activation.
2. **Provision new infrastructure:**
   - Deploy fresh environment from `infrastructure/docker-compose.yml` or K8s manifests.
   - Restore database from off-site backup (see Scenario 1).
   - Configure secrets from secret manager (not from local `.env` files).
3. **Restore services:**
   - Build and deploy from latest known-good Git commit on `main`.
   - Start services in dependency order: PostgreSQL → Redis → OPA → Internal Services → API Gateway → Frontend.
4. **Verify:**
   - Run full test suite against restored environment.
   - Verify on-chain anchor state matches off-chain records.
   - Resume normal operations with heightened monitoring for 48 hours.

### Scenario 3: Solana Program Compromise

**Trigger:** Unauthorized on-chain state modification, program vulnerability exploitation.

**Impact:** On-chain anchoring integrity compromised.

**Recovery Procedure:**

1. **Contain:** Invoke `pause` instruction to halt all program operations.
2. **Assess:** Review on-chain transaction history for unauthorized `store_batch` calls.
3. **Remediate:**
   - If program code is vulnerable: deploy patched program via upgrade authority.
   - If authority keys are compromised: transfer authority to new keypair.
4. **Recover:**
   - Identify the last valid anchor batch.
   - Re-anchor any events that occurred during the compromise window.
   - Unpause the program.
5. **Communicate:** Notify users about the integrity gap window.

### Scenario 4: Secret/Key Compromise

**Trigger:** Credential leak, insider threat, or supply-chain attack.

**Recovery Procedure:** Execute the relevant section of `KEY_ROTATION_RUNBOOK.md` (§1-§4), followed by the emergency rotation procedure in the Incident Response Plan.

### Scenario 5: CI/CD Pipeline Compromise

**Trigger:** GitHub Actions compromise, malicious dependency injection.

**Recovery Procedure:**

1. **Contain:** Disable affected workflows; revoke any leaked CI secrets.
2. **Assess:** Audit recent workflow runs for unauthorized actions.
3. **Recover:**
   - Rotate all secrets referenced in CI environment variables.
   - Review and re-pin all GitHub Actions to SHA hashes.
   - Re-enable workflows after security review.

## 5. Backup Strategy

### 5.1 Database Backups

| Backup Type | Frequency | Retention | Storage Location | Encryption |
|---|---|---|---|---|
| Full snapshot | Daily | 30 days | Off-site cloud storage (different region) | AES-256 at rest |
| WAL/incremental | Continuous | 7 days | Same cloud provider, different AZ | AES-256 at rest |
| Quarterly archive | Quarterly | 1 year | Off-site cold storage | AES-256 at rest |

### 5.2 Configuration and Code Backups

| Asset | Backup Mechanism | Retention |
|---|---|---|
| Application code | Git (GitHub) with protected branches | Permanent |
| Infrastructure-as-code | Git (same repo, `infrastructure/` directory) | Permanent |
| Secret manager config | Secret manager's built-in versioning | 90 days |
| CI/CD workflows | Git (`.github/workflows/`) | Permanent |
| Policy packs (Rego) | Git (`backend/policy-engine/policy-packs/`) | Permanent |

### 5.3 Backup Verification

| Test | Frequency | Procedure |
|---|---|---|
| Backup restoration test | Quarterly | Restore latest backup to isolated environment; verify data integrity |
| Schema compatibility test | With each migration | Verify backup restores against current schema version |
| On-chain state verification | Monthly | Cross-reference off-chain anchor records with on-chain state |

## 6. Communication During Disruption

| Audience | Channel | Responsibility | Timing |
|---|---|---|---|
| Internal team | Secure channel (Signal / out-of-band) | Incident Commander | Immediate upon BCP activation |
| Affected users | Email / status page | Communications Lead | Within 1 hour of BCP activation |
| Cloud providers | Support ticketing | Technical Lead | As needed |
| Regulators | Formal notification | Security Lead + Legal | Per regulatory requirements |

## 7. Roles During BCP Activation

| Role | Responsibility |
|---|---|
| **Incident Commander** | Declares BCP activation / deactivation; coordinates response; approves communications |
| **Technical Lead** | Executes recovery procedures; manages infrastructure restoration |
| **Communications Lead** | Manages internal and external communications |
| **Evidence Custodian** | Preserves logs and forensic evidence before restoration overwrites state |

## 8. Plan Testing

| Exercise | Frequency | Scope |
|---|---|---|
| **Tabletop walkthrough** | Biannually | Walk through each disaster scenario with the team |
| **Database restore drill** | Quarterly | Full restore from backup to isolated environment |
| **Failover simulation** | Annually | Simulate region failover or infrastructure rebuilds |
| **Communication drill** | Annually | Test all communication channels and contact lists |

Results are documented and deficiencies are tracked to resolution.

## 9. Plan Maintenance

- This plan is reviewed **annually** and after any BCP activation.
- Contact lists are verified **quarterly**.
- Recovery procedures are updated when infrastructure changes occur.
- Testing results are reviewed by the Security Lead and Engineering Lead.

---

**Approved By:** _________________________ (Engineering Lead)  
**Date:** _________________________  

**Approved By:** _________________________ (Security Lead)  
**Date:** _________________________
