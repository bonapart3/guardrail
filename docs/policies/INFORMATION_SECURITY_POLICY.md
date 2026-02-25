# Information Security Policy

**Document ID:** ISP-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Security Lead  
**Review Cadence:** Annually, or upon material change to systems/personnel  
**Classification:** Internal

---

## 1. Purpose

This Information Security Policy establishes the security framework for GuardRail, a compliance and governance middleware platform that secures AI agent financial operations. It defines the security objectives, responsibilities, and controls that protect the confidentiality, integrity, and availability of GuardRail's systems, data, and services.

This policy is the foundational document referenced by all subordinate security policies, procedures, and runbooks within the organization.

## 2. Scope

This policy applies to:

- All personnel (employees, contractors, consultants) with access to GuardRail systems, data, or infrastructure.
- All information systems, networks, and applications operated as part of the GuardRail platform.
- All data processed, stored, or transmitted by GuardRail, including:
  - Identity and credential data (KYC/sanctions/trust attributes).
  - Policy definitions and decision outcomes.
  - Movement event logs and cryptographic audit trails.
  - On-chain anchor records (Solana and Ethereum L2).
  - Authentication material (JWTs, API keys, service secrets).
- Third-party vendors and service providers with access to GuardRail data or systems.

### Out of Scope

- End-user client devices (unless connecting directly to GuardRail APIs).
- Third-party cloud provider internal security controls (covered by vendor risk assessments).

## 3. Management Commitment

The GuardRail leadership team is committed to:

1. Allocating resources necessary to implement and maintain security controls.
2. Reviewing this policy annually and after any significant security incident.
3. Fostering a security-first culture where all team members understand their responsibilities.
4. Supporting compliance with applicable legal, regulatory, and contractual obligations.
5. Conducting periodic risk assessments and acting on findings.
6. Ensuring that security considerations are integrated into all phases of the system development lifecycle.

## 4. Security Objectives

### 4.1 Confidentiality

- Protect sensitive data (credentials, private keys, identity attributes) from unauthorized disclosure.
- Enforce encryption in transit (TLS/mTLS) and at rest (database, volume, and backup encryption).
- Restrict access to information on a need-to-know basis.

### 4.2 Integrity

- Ensure the accuracy and completeness of policy decisions, movement events, and anchor records.
- Maintain tamper-evidence through cryptographic hash chains and on-chain Merkle root anchoring.
- Enforce change management controls for all system modifications.

### 4.3 Availability

- Maintain service availability targets appropriate to the criticality of each component.
- Implement redundancy, failover, and disaster recovery capabilities for production systems.
- Define and test recovery time objectives (RTO) and recovery point objectives (RPO).

## 5. Security Principles

1. **Defense in Depth** — Multiple overlapping controls at network, application, data, and operational layers.
2. **Least Privilege** — Grant minimum necessary access; revoke promptly upon role change or departure.
3. **Separation of Duties** — No single individual should control all aspects of a critical function.
4. **Fail Secure** — Systems must deny access by default upon failure (e.g., reject requests if auth service is unavailable).
5. **Auditability** — All security-relevant events must be logged, retained, and available for review.
6. **Supply Chain Integrity** — Only vetted, audited, and licensed dependencies may be included in production builds.

## 6. Roles and Responsibilities

| Role | Responsibilities |
|---|---|
| **Security Lead** | Owns this policy; leads risk assessments, incident response, vendor evaluations; approves security exceptions. |
| **Engineering Lead** | Ensures code changes comply with security standards; owns CI/CD security gates; approves production deployments. |
| **On-Call Engineer** | First responder for security alerts; executes incident playbooks; escalates per IRP. |
| **All Personnel** | Complete security awareness training; report security concerns; follow access control policies; protect credentials. |
| **Core Reviewers** | Review and approve code changes for security implications; mandatory signoff on critical path changes. |

## 7. Supporting Policies and Procedures

This ISP is supported by the following subordinate documents, each maintained in the `docs/` directory:

| Document | Purpose |
|---|---|
| `policies/INCIDENT_RESPONSE_PLAN.md` | Procedures for detecting, responding to, and recovering from security incidents. |
| `policies/BUSINESS_CONTINUITY_PLAN.md` | Business continuity and disaster recovery procedures. |
| `policies/DATA_CLASSIFICATION_POLICY.md` | Data classification tiers and handling requirements. |
| `policies/DATA_RETENTION_POLICY.md` | Retention periods and disposal procedures by data class. |
| `policies/VENDOR_RISK_MANAGEMENT_POLICY.md` | Third-party risk assessment and monitoring procedures. |
| `policies/ACCESS_REVIEW_PROCEDURES.md` | Access provisioning, review, and revocation procedures. |
| `security/KEY_ROTATION_RUNBOOK.md` | Key and secret rotation procedures (scheduled and emergency). |
| `security/EMERGENCY_PATCH_POLICY.md` | Emergency vulnerability patch SLAs and workflow. |
| `PRODUCTION_HARDENING_CHECKLIST.md` | Technical hardening status and session-by-session progress. |

## 8. Compliance and Enforcement

### 8.1 Compliance

- Compliance with this policy is mandatory for all personnel.
- The Security Lead will conduct periodic reviews to verify adherence.
- Self-assessments will be performed quarterly using the production hardening checklist and self-audit tooling (`scripts/security/run_self_audit.sh`).

### 8.2 Exceptions

- Security exceptions must be documented, justified, time-bounded, and approved by the Security Lead.
- Approved exceptions are recorded in the risk register with compensating controls noted.

### 8.3 Violations

- Violations of this policy may result in disciplinary action, up to and including termination of access and/or employment.
- Suspected violations should be reported to the Security Lead immediately.

## 9. Policy Review

This policy will be reviewed:

- **Annually** as part of the security program review cycle.
- **Upon material change** to systems, personnel, or threat landscape.
- **After any Sev-1 security incident** to capture lessons learned.

Review outcomes will be documented and communicated to all personnel.

---

**Approved By:** _________________________ (Security Lead)  
**Date:** _________________________  

**Approved By:** _________________________ (Engineering Lead)  
**Date:** _________________________
