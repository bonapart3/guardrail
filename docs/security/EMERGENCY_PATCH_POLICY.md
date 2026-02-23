# Emergency Vulnerability Patch Policy

## Scope

This policy covers the discovery, triage, and patching of high or critical vulnerabilities in third-party dependencies (Rust crates, npm packages, Docker base images) used in the GuardRail production environment.

## SLAs (Service Level Agreements)

* **Critical** (CVSS 9.0 - 10.0, or actively exploited in the wild):
  * Triage & Acknowledgment: < 4 hours
  * Patch deployed to staging: < 12 hours
  * Patch deployed to production: < 24 hours
* **High** (CVSS 7.0 - 8.9):
  * Triage & Acknowledgment: < 12 hours
  * Patch deployed to staging: < 24 hours
  * Patch deployed to production: < 48 hours
* **Medium/Low**: Bundled with regular weekly or bi-weekly maintenance releases.

## Roles & Ownership

1. **Security Lead (Primary Owner):** Responsible for evaluating Dependabot/cargo-audit signals and triggering the emergency patch workflow.
2. **On-Call Engineer:** Responsible for building, testing, and deploying the hotfix.
3. **Core Reviewer:** PRs fixing Critical/High vulnerabilities require at least one approval from a designated Core Reviewer.

## Emergency Patch Workflow

1. **Alert Received:** via GitHub Dependabot, `cargo audit` CI failure, or external disclosure.
2. **Impact Assessment:** Security Lead determines if the vulnerable code path is actually reachable in `guardrail` (e.g., is the vulnerable crate feature active?).
3. **Branching:** Create a hotfix branch `hotfix/YYYYMMDD-<vuln-id>`.
4. **Upgrade:** Update `Cargo.toml`/`package.json` to the minimum version that resolves the CVE. Run `cargo update -p <crate>` to minimize blast radius.
5. **Testing:**
   * Run full test suite: `cargo test --workspace`
   * Run security gates: `cargo deny check`, `cargo audit`
6. **Deployment:** Merge to `main` bypassing standard non-emergency wait times, wait for CI to greenlight, and trigger production release.

## Temporary Mitigations

If a patch is not yet available from the upstream maintainer:

* Disable the affected feature or module entirely.
* Implement WAF/Gateway rules to block input vectors that trigger the vulnerability.
* Downgrade to a known-safe older version if compatible.
