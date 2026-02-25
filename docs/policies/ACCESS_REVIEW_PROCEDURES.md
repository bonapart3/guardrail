# Access Review and User Provisioning Procedures

**Document ID:** ARP-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Security Lead  
**Review Cadence:** Quarterly (access reviews); Annually (procedure review)  
**Classification:** Internal  
**Parent Policy:** `policies/INFORMATION_SECURITY_POLICY.md`

---

## 1. Purpose

This document defines the procedures for provisioning, reviewing, modifying, and revoking access to GuardRail systems, infrastructure, and data. It ensures that access is granted on a least-privilege basis and promptly revoked when no longer needed.

## 2. Scope

This procedure covers access to:

- Source code repositories (GitHub)
- CI/CD pipelines (GitHub Actions, secrets)
- Cloud infrastructure (compute, networking, databases)
- Secret management systems (Vault, Key Vault, SSM)
- Production and staging environments
- Database access (PostgreSQL)
- Monitoring and logging platforms (Axiom, Sentry)
- Blockchain wallets and signing authority (Solana, Ethereum)

## 3. Access Provisioning

### 3.1 New User Onboarding

| Step | Action | Owner | Timeline |
|---|---|---|---|
| 1 | Manager submits access request specifying: user identity, role, required systems, justification | Requesting Manager | Day 0 |
| 2 | Security Lead reviews request against least-privilege principle | Security Lead | Within 1 business day |
| 3 | If approved, grant access per the Role-Based Access Matrix (§4) | Engineering Lead | Within 1 business day |
| 4 | User completes security awareness orientation | New User | Within 1 week |
| 5 | Document access granted in the Access Register (§7) | Security Lead | Same day as provisioning |

### 3.2 Access Change (Role Change)

1. Manager submits an access modification request documenting the role change.
2. Security Lead reviews current access and determines modifications:
   - **Add:** New access needed for new role.
   - **Remove:** Access no longer needed for new role.
3. Apply changes and update the Access Register.

### 3.3 Temporary/Emergency Access

- Temporary access is granted with a defined expiration date (maximum 30 days).
- Emergency access (break-glass) is granted by the Security Lead and must be:
  - Logged with justification.
  - Revoked within 24 hours of the emergency being resolved.
  - Reviewed in the next access review cycle.

## 4. Role-Based Access Matrix

| Role | GitHub Repo | CI Secrets | Cloud Infra | Prod DB (Direct) | Secret Manager | Monitoring | Blockchain Signing |
|---|---|---|---|---|---|---|---|
| **Security Lead** | Admin | Admin | Read-only + break-glass | Read-only + break-glass | Admin | Admin | Authorize only (no signing) |
| **Engineering Lead** | Admin | Admin | Admin | Read-only + break-glass | Read-only | Admin | No access |
| **Senior Engineer** | Write | Read-only | Read-only | No access | No access | Read-only | No access |
| **Engineer** | Write | No access | No access | No access | No access | Read-only | No access |
| **Contractor** | Write (scoped repos only) | No access | No access | No access | No access | No access | No access |
| **Service Accounts** | N/A | Per-service scoped | Per-service scoped | Per-service scoped | Per-service read | N/A | `chain-anchor` service only |

### Notes on Special Access

- **Production database direct access** is restricted to break-glass scenarios only. All normal data access occurs through application APIs.
- **Blockchain signing authority** is held only by the `chain-anchor` service account. Human signing is only for key rotation and emergency operations.
- **CI secrets** are scoped per environment (development, staging, production) and per repository.

## 5. Access Reviews

### 5.1 Quarterly Access Review

| Step | Action | Owner |
|---|---|---|
| 1 | Generate a report of all current access across all systems | Engineering Lead |
| 2 | Review each user's access against their current role and the Role-Based Access Matrix | Security Lead |
| 3 | Identify and flag: excessive access, stale accounts, orphaned service accounts | Security Lead |
| 4 | Remediate flagged items (revoke, modify, or document exception) | Engineering Lead |
| 5 | Document review findings and actions in the Access Review Log | Security Lead |
| 6 | Sign off on review completion | Security Lead + Engineering Lead |

**Quarterly Review Template:**

```markdown
# Access Review: Q[N] YYYY

## Review Period: YYYY-MM-DD to YYYY-MM-DD
## Reviewer: [Name]
## Date Completed: YYYY-MM-DD

## Summary
- Total users reviewed: ___
- Access modifications made: ___
- Accounts deactivated: ___
- Exceptions documented: ___

## Findings

| User | System | Finding | Action Taken |
|---|---|---|---|
| | | | |

## Service Account Review

| Account | System | Purpose | Still Needed? | Action |
|---|---|---|---|---|
| | | | | |

## Sign-Off
- Security Lead: _______________ Date: ___
- Engineering Lead: _______________ Date: ___
```

### 5.2 Annual Comprehensive Review

In addition to the quarterly review, an annual comprehensive review includes:

- Verification that all access aligns with documented roles and responsibilities.
- Review of all service accounts and API keys for continued necessity.
- Review of all GitHub Actions secrets and CI/CD access tokens.
- Audit of cloud IAM policies against least-privilege.
- Review of Solana authorized_anchor list against intended signing keys.
- Verification that offboarded personnel have no remaining access.

## 6. Access Revocation

### 6.1 Voluntary Departure

| Step | Action | Owner | Timeline |
|---|---|---|---|
| 1 | Manager notifies Security Lead of departure date | Manager | Upon notice |
| 2 | Revoke all system access | Engineering Lead | **Last business day or earlier** |
| 3 | Deactivate GitHub account from organization | Engineering Lead | Same day |
| 4 | Rotate any shared secrets the user had access to | Engineering Lead | Within 24 hours |
| 5 | Review and revoke any personal API keys | Security Lead | Same day |
| 6 | Update Access Register | Security Lead | Same day |

### 6.2 Involuntary Termination

| Step | Action | Owner | Timeline |
|---|---|---|---|
| 1 | HR/Manager notifies Security Lead (confidentially, before notification to employee) | Manager | Before employee notification |
| 2 | **Immediately** revoke all access upon notification to employee | Engineering Lead | **Within 1 hour** |
| 3 | Rotate any shared secrets the user had access to | Engineering Lead | **Within 4 hours** |
| 4 | Review recent activity logs for the user | Security Lead | Within 24 hours |
| 5 | Update Access Register | Security Lead | Same day |

### 6.3 Contractor/Vendor Offboarding

- Remove all access upon contract end date.
- Verify removal from all systems within 1 business day.
- Rotate any shared credentials the contractor had access to.

## 7. Access Register

Maintain a centralized Access Register documenting:

| Field | Description |
|---|---|
| User | Name and email |
| Role | Current role title |
| Systems | List of systems with access level |
| Provisioned Date | When access was granted |
| Last Review Date | Date of most recent access review |
| Expiration (if temporary) | Expiration date for temporary access |
| Notes | Any exceptions, justifications, or special conditions |

The Access Register is stored in a secure, access-controlled location (not in the public repository). It is the source of truth for all access reviews.

## 8. Monitoring and Enforcement

- Failed authentication attempts are logged at the API Gateway.
- Unusual access patterns trigger alerts (when monitoring stack is deployed).
- Service-to-service requests are signed with HMAC and validated (`X-Service-Signature`).
- GitHub repository access is enforced via branch protection rules (required reviews, signed commits).

---

**Approved By:** _________________________ (Security Lead)  
**Date:** _________________________
