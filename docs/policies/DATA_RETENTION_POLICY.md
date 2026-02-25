# Data Retention and Disposal Policy

**Document ID:** DRP-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Security Lead  
**Review Cadence:** Annually  
**Classification:** Internal  
**Parent Policy:** `policies/INFORMATION_SECURITY_POLICY.md`

---

## 1. Purpose

This policy defines the retention periods and disposal procedures for data processed by GuardRail, ensuring compliance with legal, regulatory, and contractual obligations while minimizing the risk of retaining data beyond its useful life.

## 2. Scope

All data processed, stored, or transmitted by GuardRail systems, including databases, log files, backups, cached data, and on-chain records.

## 3. Retention Schedule

### 3.1 Application Data

| Data Category | Classification | Retention Period | Justification | Disposal Method |
|---|---|---|---|---|
| Identity records | Confidential | Lifetime of account + 5 years | Regulatory KYC/AML requirements | Secure deletion from DB + backups |
| Identity credentials (KYC, sanctions status) | Confidential | Lifetime of account + 5 years | Regulatory | Secure deletion |
| Policy definitions (Rego source) | Internal | Permanent (version-controlled) | Business continuity | N/A (Git history) |
| Policy decision logs | Confidential | 7 years | Financial compliance audit trail | Secure deletion |
| Movement events | Confidential | 7 years | Financial compliance audit trail, anchored on-chain | Secure deletion (off-chain); on-chain is permanent |
| Anchor batch records | Confidential | 7 years | Audit trail linking off-chain to on-chain | Secure deletion |
| On-chain anchors (Solana/Ethereum) | Public | Permanent | Immutable by design | N/A (blockchain immutability) |

### 3.2 Authentication & Session Data

| Data Category | Classification | Retention Period | Justification | Disposal Method |
|---|---|---|---|---|
| User sessions (JWTs) | Confidential | JWT expiry (1 hour default) | Short-lived by design | Automatic expiry |
| Refresh tokens | Confidential | 7 days (configurable via `REFRESH_TOKEN_EXPIRY_DAYS`) | Session management | DB cleanup job |
| API keys | Confidential | Lifetime of key + 90 days (audit trail) | Access management | Secure deletion |
| Auth attempt logs | Internal | 1 year | Security monitoring | Automated purge |

### 3.3 Cryptographic Material

| Data Category | Classification | Retention Period | Justification | Disposal Method |
|---|---|---|---|---|
| Service auth secrets (current) | Restricted | Active use only | Security | Cryptographic erasure upon rotation |
| Service auth secrets (retired) | Restricted | 0 days post-rotation | No value after rotation | Immediate cryptographic erasure |
| JWT signing keys (current) | Restricted | Active use only | Security | Cryptographic erasure upon rotation |
| JWT signing keys (retired) | Restricted | 0 days post-rotation | No value after rotation | Immediate cryptographic erasure |
| Solana keypairs (retired) | Restricted | 90 days post-rotation (audit trail) | Emergency investigation | Cryptographic erasure |

### 3.4 Operational Data

| Data Category | Classification | Retention Period | Justification | Disposal Method |
|---|---|---|---|---|
| Application logs (structured) | Internal | 1 year | Operational troubleshooting | Automated purge |
| CI/CD pipeline logs | Internal | 90 days | Build reproducibility | Platform automatic cleanup |
| SBOM artifacts | Public | 1 year per version | Supply chain audit | Standard deletion |
| Cargo-geiger reports | Internal | 1 year per version | Unsafe code inventory | Standard deletion |
| Security scan results | Internal | 1 year | Vulnerability tracking | Standard deletion |
| Database backups (full) | Confidential | 30 days | Recovery capability | Secure deletion + verification |
| Database backups (archived) | Confidential | 1 year | Long-term recovery | Secure deletion + verification |
| Redis cache data | Internal | Ephemeral (TTL-based) | Cache only, no durable requirement | Automatic TTL expiry |

## 4. Disposal Procedures

### 4.1 Secure Deletion (for Confidential and Restricted data)

1. **Database records:** Use `DELETE` with verification, followed by `VACUUM` to reclaim space. For bulk disposal, use truncation with audit logging.
2. **Files and volumes:** Overwrite with random data before deletion, or use encrypted volumes where deletion of the encryption key constitutes cryptographic erasure.
3. **Backups:** Ensure disposed data is removed from all backup copies within the backup retention window, or document the gap with a compensating control (access restriction on backups).
4. **Cloud storage:** Use provider-specific secure deletion features (e.g., Azure Soft Delete disabled, AWS S3 lifecycle policies).

### 4.2 Standard Deletion (for Internal and Public data)

1. Standard file deletion or database record removal.
2. No special overwrite requirements.
3. Ensure removal from active storage; backup copies may persist through normal backup lifecycle.

### 4.3 Disposal Verification

- Quarterly: Verify that retention automation is operating correctly.
- Annually: Audit a sample of data categories to confirm disposal is occurring per schedule.
- Document verification results and retain for 1 year.

## 5. Legal Hold

If GuardRail receives a legal hold notice, litigation preservation request, or regulatory inquiry:

1. **Immediately suspend** all disposal activities for the affected data categories.
2. Notify the Security Lead and legal counsel.
3. Document the hold, including scope, start date, and requesting party.
4. Resume normal disposal only after written release from legal counsel.

## 6. Responsibilities

| Role | Responsibility |
|---|---|
| **Security Lead** | Owns this policy; approves exceptions; ensures compliance. |
| **Engineering Lead** | Implements automated retention and disposal mechanisms. |
| **All Personnel** | Follow retention requirements; do not retain data beyond defined periods without approval. |

---

**Approved By:** _________________________ (Security Lead)  
**Date:** _________________________
