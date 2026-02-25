# Data Classification Policy

**Document ID:** DCP-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Security Lead  
**Review Cadence:** Annually  
**Classification:** Internal  
**Parent Policy:** `policies/INFORMATION_SECURITY_POLICY.md`

---

## 1. Purpose

This policy defines how GuardRail classifies data by sensitivity, and the handling, storage, transmission, and disposal requirements for each classification tier. It ensures that all personnel understand their obligations for protecting data proportionate to its sensitivity.

## 2. Scope

This policy applies to all data processed, stored, or transmitted by GuardRail systems, including but not limited to:

- Identity and credential attributes
- Policy definitions and decision logs
- Movement event records and audit trails
- Cryptographic material (keys, secrets, tokens)
- On-chain anchor records
- Operational logs and monitoring data

## 3. Classification Tiers

### Tier 1 — Restricted (Highest Sensitivity)

**Definition:** Data whose disclosure, modification, or loss could cause severe business, legal, or financial harm.

**Examples in GuardRail:**

| Data | Location | Justification |
|---|---|---|
| Private keys (Solana, Ethereum) | Secret manager / `SOLANA_KEYPAIR_PATH` | Controls on-chain signing authority |
| `SERVICE_AUTH_SECRET` | Secret manager / environment variable | Forgery of all internal service requests |
| `JWT_SECRET` | Secret manager / environment variable | Fabrication of any user session |
| Database credentials | Secret manager / `DATABASE_URL` | Full data access |
| KYC provider API keys | Secret manager | Access to sanctions/identity verification services |

**Handling Requirements:**

- **Storage:** Must be stored in an approved secret manager (Vault, Azure Key Vault, AWS SSM). Never in source code, `.env` files in production, or unencrypted volumes.
- **Transit:** Encrypted (TLS 1.2+ or SSH).
- **Access:** Restricted to service accounts and the Security Lead. No human access in production without break-glass procedure.
- **Logging:** Access to Restricted data must be logged and auditable.
- **Rotation:** Per `KEY_ROTATION_RUNBOOK.md` schedule.
- **Disposal:** Cryptographic erasure; overwrite with random data.

### Tier 2 — Confidential

**Definition:** Data whose disclosure could harm business operations or violate privacy commitments.

**Examples in GuardRail:**

| Data | Location | Justification |
|---|---|---|
| Identity attributes (KYC status, sanctions status, trust scores) | PostgreSQL `identities`, `credentials` tables | Privacy-sensitive personal/compliance data |
| Policy decision outcomes (allow/deny/approve with context) | PostgreSQL `policy_decisions` table; logs | Business-sensitive compliance logic |
| API keys (customer-facing) | PostgreSQL `api_keys` table | Customer access credentials |
| User sessions (JWTs, refresh tokens) | In-memory / PostgreSQL / Redis | User impersonation if leaked |
| Anchor batch metadata (Merkle roots, event counts) before on-chain commitment | PostgreSQL `anchor_batches` table | Pre-publication integrity risk |

**Handling Requirements:**

- **Storage:** Encrypted at rest (AES-256). Database volumes must use encryption.
- **Transit:** Encrypted (TLS 1.2+).
- **Access:** Need-to-know basis; authenticated and authorized access only.
- **Logging:** Access and modifications are logged.
- **Retention:** Per `DATA_RETENTION_POLICY.md`.
- **Disposal:** Secure deletion; verify removal from backups within retention window.

### Tier 3 — Internal

**Definition:** Data intended for internal use only; disclosure would cause limited harm.

**Examples in GuardRail:**

| Data | Location | Justification |
|---|---|---|
| Policy pack source code (Rego) | `backend/policy-engine/policy-packs/` | Internal business logic |
| Architecture and deployment docs | `docs/` directory | Internal operational knowledge |
| Self-audit reports | `docs/SELF_AUDIT_REPORT_*.md` | Internal findings |
| Service configuration (non-secret) | `.env.example`, `docker-compose.yml` | Operational parameters |
| CI/CD pipeline definitions | `.github/workflows/` | Build and deployment logic |

**Handling Requirements:**

- **Storage:** Standard organizational storage; no special encryption beyond platform defaults.
- **Transit:** Prefer encrypted channels; unencrypted internal sharing acceptable for non-sensitive items.
- **Access:** All authenticated team members.
- **Logging:** Standard access logging.
- **Disposal:** Standard deletion.

### Tier 4 — Public

**Definition:** Data explicitly intended for public consumption. No harm from disclosure.

**Examples in GuardRail:**

| Data | Location | Justification |
|---|---|---|
| `README.md` | Repository root | Public project description |
| `CODE_OF_CONDUCT.md` | Repository root | Public community standards |
| `LICENSE` | Repository root | Open-source license |
| On-chain anchor records (post-commitment) | Solana / Ethereum blockchains | Publicly verifiable by design |
| Published SBOM artifacts | CI artifacts | Supply chain transparency |

**Handling Requirements:**

- **Storage:** No restrictions.
- **Transit:** No restrictions.
- **Access:** Unrestricted.
- **Disposal:** No special requirements.

## 4. Classification Process

### 4.1 Default Classification

- All new data is classified as **Internal** by default unless explicitly classified otherwise.
- Data containing credentials, keys, or PII defaults to **Restricted** or **Confidential** respectively.

### 4.2 Reclassification

- Data may be reclassified based on changing business requirements or risk assessments.
- Reclassification must be approved by the Security Lead.
- When data is reclassified upward (e.g., Internal → Confidential), existing instances must be migrated to meet the new tier's handling requirements within 30 days.

## 5. Labeling

- Source code files containing handling instructions for Restricted data should include a comment header: `// Classification: Restricted — see DATA_CLASSIFICATION_POLICY.md`
- Documentation files should include a `Classification:` field in their metadata header.
- Database tables containing Confidential or Restricted data are tagged in the data dictionary (see schema documentation).

## 6. Responsibilities

| Role | Responsibility |
|---|---|
| **Data Owner** (service team lead) | Classify data within their service domain; ensure handling requirements are met. |
| **Security Lead** | Review classifications; approve reclassifications; audit compliance. |
| **All Personnel** | Handle data according to its classification; report misclassified data. |

---

**Approved By:** _________________________ (Security Lead)  
**Date:** _________________________
