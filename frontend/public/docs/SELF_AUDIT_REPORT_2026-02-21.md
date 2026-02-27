# GuardRail Self-Audit Report

Date: 2026-02-21  
Scope: Rust services, Solana Anchor program, OPA/Rego policy packs, CI security gates.

## Executive Summary

This pass focused on low-cost, high-yield hardening before external audit intake. The largest net-new controls are policy-pack unit tests + linting in CI, unsafe-code inventory in CI, a repository-grounded threat model draft, and an executable self-audit runner script. Key blockers remain around reproducible Rust security gates in an offline/local environment and pending manual Solana account/signer review.

## Changes Implemented in This Pass

- Added Rego unit tests for all policy packs:
  - `backend/policy-engine/policy-packs/tests/withdrawal_tiers_test.rego`
  - `backend/policy-engine/policy-packs/tests/sanctions_blocklist_test.rego`
  - `backend/policy-engine/policy-packs/tests/agent_guardrails_test.rego`
  - `backend/policy-engine/policy-packs/tests/ai_flash_loan_guard_test.rego`
  - `backend/policy-engine/policy-packs/tests/rwa_custody_flows_test.rego`
  - `backend/policy-engine/policy-packs/tests/agent_trust_score_test.rego`
- Added Rego quality gate script:
  - `scripts/security/run_rego_policy_checks.sh`
- Added end-to-end self-audit runner:
  - `scripts/security/run_self_audit.sh`
- Extended CI security workflow:
  - Added OPA + Regal Rego checks (90% threshold per policy pack).
  - Added `cargo-geiger` install + unsafe inventory artifact.
  - Upgraded `cargo deny` command to include advisories.
  - File: `.github/workflows/security.yml`
- Added threat model draft:
  - `guardrail-threat-model.md`

## Validation Evidence (This Environment)

- `cargo clippy --workspace --all-targets -- -D warnings`:
  - Failed due SQLx compile-time query requirements against unavailable DB host.
  - Additional lint findings: unused `DateTime` imports in selected services.
- `cargo audit`:
  - Blocked by sandbox network restrictions and advisory DB lock path constraints.
- `cargo deny -L error check advisories bans sources`:
  - Blocked by offline index resolution in this sandbox.
- `opa` / `regal`:
  - Not installed in this sandbox; checks wired for CI and reproducible local execution.

## Findings and Status

### High: Offline Reproducibility

- Rust security gates are not currently reproducible in a clean local offline flow.
  - Impact: weakens confidence in "religious" clippy/audit cadence.
  - Evidence: SQLx macro failures in `backend/*/src/main.rs` with missing DB/offline cache.
  - Status: Open.

### High: Solana Manual Review

- Solana signer/account constraint correctness is not yet backed by explicit manual review artifact.
  - Impact: elevated risk of authz mistakes in privileged instructions.
  - Evidence: `contracts/solana/programs/guardrail/src/lib.rs`.
  - Status: Open.

### Medium: Rego Policy Coverage

- Rego policy bypass coverage was previously undocumented and un-enforced.
  - Impact: policy regressions could ship silently.
  - Evidence: no pre-existing `_test.rego` suite for policy packs.
  - Status: Fixed in this pass via test suite + CI gate.

### Medium: Unsafe Rust Visibility

- Unsafe Rust usage visibility was missing from CI reports.
  - Impact: harder to triage unsafe hotspots before external review.
  - Evidence: no prior `cargo-geiger` job.
  - Status: Fixed in this pass via artifact workflow.

## Recommended Next Actions (2-4 Weeks)

1. Run `scripts/security/run_self_audit.sh` in a network-enabled CI/dev environment and store signed outputs under `docs/`.
2. Resolve SQLx gate reproducibility:
   - either ensure full offline query cache is complete,
   - or provision DB in clippy/security jobs.
3. Perform manual Solana security review for signer checks, optional account constraints, and CPI safety; capture findings as a checklist report.
4. Launch focused community pre-audit bounty with strict scope and triage SLA.
5. Send phase-1 focused audit requests (Rust policy backend + Rego + ledger anchoring integrity) to Zellic, Sec3, Halborn.
