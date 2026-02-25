# Vendor and Third-Party Risk Management Policy

**Document ID:** VRM-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Security Lead  
**Review Cadence:** Annually  
**Classification:** Internal  
**Parent Policy:** `policies/INFORMATION_SECURITY_POLICY.md`

---

## 1. Purpose

This policy establishes the framework for evaluating, monitoring, and managing security risks associated with third-party vendors and service providers that GuardRail depends on. It ensures that vendor relationships do not introduce unacceptable risk to GuardRail's security posture.

## 2. Scope

This policy covers all third-party vendors and service providers that:

- Process, store, or transmit GuardRail data.
- Provide infrastructure or hosting services.
- Supply software dependencies included in GuardRail builds.
- Provide external APIs or services integrated into GuardRail operations.

## 3. Vendor Inventory

The following table represents the current vendor inventory. This inventory must be reviewed and updated quarterly.

### 3.1 Infrastructure Providers

| Vendor | Service | Data Access | Criticality | Last Assessed |
|---|---|---|---|---|
| Cloud Provider (Azure/AWS/GCP) | Compute, storage, networking, managed DB | Full infrastructure access | Critical | _Pending_ |
| GitHub | Source code hosting, CI/CD, secrets | Source code, CI secrets | Critical | _Pending_ |
| Docker Hub | Base container images | Build-time only | High | _Pending_ |

### 3.2 Blockchain Infrastructure

| Vendor | Service | Data Access | Criticality | Last Assessed |
|---|---|---|---|---|
| Solana RPC Provider (e.g., Helius, QuickNode) | Solana blockchain access | Transaction data, public keys | High | _Pending_ |
| Ethereum RPC Provider (e.g., Alchemy, Infura) | Ethereum L2 access | Transaction data, public keys | High | _Pending_ |

### 3.3 Security & Compliance Providers

| Vendor | Service | Data Access | Criticality | Last Assessed |
|---|---|---|---|---|
| Chainalysis | Sanctions/AML screening | Wallet addresses, identity hashes | High | _Pending_ |
| Elliptic | AML intelligence | Wallet addresses | Medium | _Pending_ |

### 3.4 Monitoring & Observability

| Vendor | Service | Data Access | Criticality | Last Assessed |
|---|---|---|---|---|
| Axiom | Log aggregation | Application logs (may contain operational data) | Medium | _Pending_ |
| Sentry | Error tracking | Stack traces, request context | Medium | _Pending_ |

### 3.5 Software Dependencies (Supply Chain)

| Category | Management Tool | Monitoring | Criticality |
|---|---|---|---|
| Rust crates | `cargo-audit`, `cargo-deny`, Dependabot | Daily security updates, weekly version updates | High |
| NPM packages | Dependabot, `npm audit` | Daily security updates, weekly version updates | Medium |
| GitHub Actions | Dependabot | Daily security updates | Medium |
| Docker base images | Dependabot | Daily security updates | High |

## 4. Risk Assessment Process

### 4.1 Initial Assessment (Onboarding)

Before engaging a new vendor or adopting a new external dependency:

1. **Identify data scope:** What GuardRail data will the vendor access, process, or store?
2. **Classify vendor criticality:**
   - **Critical:** Service outage would cause total GuardRail outage.
   - **High:** Service outage would degrade core functionality.
   - **Medium:** Service outage would affect non-core features.
   - **Low:** Convenience or optimization only.
3. **Evaluate security posture:**
   - Does the vendor hold SOC 2 Type II, ISO 27001, or equivalent certification?
   - Does the vendor publish a security practices page or trust center?
   - Does the vendor offer encryption at rest and in transit?
   - Does the vendor have a vulnerability disclosure program?
   - Does the vendor's SLA meet our RTO/RPO requirements?
4. **Document findings** using the Vendor Assessment Questionnaire (§6).
5. **Approve or reject:** Security Lead approves based on assessment.

### 4.2 Ongoing Monitoring

| Activity | Frequency | Responsibility |
|---|---|---|
| Review vendor security certifications | Annually | Security Lead |
| Monitor vendor security incidents/advisories | Continuous | Security Lead |
| Review dependency vulnerability alerts | Daily (automated via Dependabot/cargo-audit) | Engineering Lead |
| Review vendor SLA performance | Quarterly | Engineering Lead |
| Re-assess Critical/High vendors | Annually | Security Lead |
| Re-assess Medium/Low vendors | Every 2 years | Security Lead |

### 4.3 Vendor Offboarding

When a vendor relationship is terminated:

1. Revoke all access credentials and API keys associated with the vendor.
2. Request confirmation from the vendor that all GuardRail data has been deleted.
3. Remove vendor integrations from codebase.
4. Update the vendor inventory.
5. Document the offboarding in the vendor log.

## 5. Contractual Requirements

For Critical and High-criticality vendors, contracts should include:

- **Data processing terms:** Clear definition of what data the vendor may access and for what purpose.
- **Security requirements:** Encryption, access controls, and incident notification obligations.
- **Breach notification SLA:** Vendor must notify GuardRail within 24 hours of a confirmed security incident affecting GuardRail data.
- **Audit rights:** Right to request evidence of security controls (SOC 2 report, penetration test results).
- **Data return/deletion:** Upon termination, vendor must return or securely delete all GuardRail data within 30 days.
- **Subprocessor notification:** Vendor must notify GuardRail of new subprocessors that will access GuardRail data.

## 6. Vendor Assessment Questionnaire

Use this questionnaire for initial and periodic vendor assessments:

```markdown
# Vendor Assessment: [Vendor Name]
# Date: YYYY-MM-DD
# Assessed By: [Name]

## General
- Vendor Name:
- Service Provided:
- Data Classification of data shared:
- Criticality (Critical/High/Medium/Low):

## Security Posture
- [ ] SOC 2 Type II report available? (Date: ___)
- [ ] ISO 27001 certified? (Date: ___)
- [ ] Published security/trust center URL:
- [ ] Encryption at rest?
- [ ] Encryption in transit (TLS 1.2+)?
- [ ] MFA enforced for vendor personnel?
- [ ] Vulnerability disclosure program?
- [ ] Incident notification SLA defined?

## Data Handling
- [ ] What GuardRail data does the vendor access?
- [ ] Is data stored outside of our direct control?
- [ ] Data residency/jurisdiction:
- [ ] Data deletion/return procedure documented?

## Availability
- [ ] SLA uptime guarantee: ___%
- [ ] Historical uptime (last 12 months): ___%
- [ ] Meets our RTO/RPO requirements?

## Risk Assessment
- Residual Risk Level: (Low / Medium / High / Critical)
- Compensating Controls:
- Approval: (Approved / Conditional / Rejected)
- Conditions (if any):

## Signatures
- Assessed By: _______________ Date: ___
- Approved By: _______________ Date: ___
```

## 7. Risk Acceptance

- **Low/Medium** residual risk: Approved by Security Lead.
- **High** residual risk: Requires documented compensating controls and Engineering Lead co-approval.
- **Critical** residual risk: Must be escalated; vendor should not be engaged without risk reduction or executive approval.

## 8. Supply Chain Specific Controls

In addition to vendor-level assessment, software supply chain risks are managed through:

| Control | Tool | Evidence |
|---|---|---|
| Known vulnerability scanning | `cargo audit`, Dependabot alerts | CI pipeline (`security.yml`) |
| License compliance | `cargo deny` with `deny.toml` allowlist | CI pipeline (`security.yml`) |
| Source restriction | `deny.toml` denies unknown registries/git sources | `deny.toml` §sources |
| SBOM generation | `cargo-cyclonedx` | CI artifact (`sbom.cdx.json`) |
| Unsafe code inventory | `cargo-geiger` | CI artifact (`cargo-geiger.txt`) |
| Automated patching | Dependabot (daily security, weekly features) | `.github/dependabot.yml` |
| Emergency patching | `EMERGENCY_PATCH_POLICY.md` SLAs | `docs/security/EMERGENCY_PATCH_POLICY.md` |

---

**Approved By:** _________________________ (Security Lead)  
**Date:** _________________________
