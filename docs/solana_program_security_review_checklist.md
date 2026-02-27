# GuardRail Solana Program Security Review Checklist

Date: 2026-02-21
Reviewer: Tyler / Veridicus.io (internal)
Program: `contracts/solana/programs/guardrail/src/lib.rs`
Anchor version: `0.29.0`
Status: Completed manual static review (default build path)

## Scope

Manual review of all instruction handlers and account constraints in `contracts/solana/programs/guardrail/src/lib.rs`, plus config cross-checks in:

- `contracts/solana/programs/guardrail/Cargo.toml`
- `contracts/solana/Anchor.toml`

## Method

- Reviewed signer and authorization logic per instruction.
- Reviewed PDA seed/bump constraints, mutability, and close behavior.
- Reviewed arithmetic safety and state transition guards.
- Reviewed CPI exposure (direct and indirect) in this module.

## Instruction Review

| Instruction | Purpose | Signer/AuthZ | PDA/Constraint Review | CPI + Mutability Review | Findings | Status |
|---|---|---|---|---|---|---|
| `initialize` | Initialize singleton state PDA | `authority: Signer` required | `state` uses deterministic PDA (`seeds=[b"state"]`, bump persisted) | Expected mutable payer/state only; no external CPI | No open issues | OK |
| `store_batch` | Anchor a batch commitment | `anchor: Signer`; runtime guard enforces `authority OR authorized_anchor` | `state` and `batch` PDA constraints are present; optional `authorized_anchor` is seed-bound to signer | No external CPI; mutable only where expected | Prior auth/event-count/overflow issues are fixed in current code | OK |
| `store_batch_compressed` (`cfg(feature = "compressed-nfts")`) | Compressed anchoring variant | Same runtime auth checks as `store_batch` | References context/types not present in this module; feature not declared in crate features | Not in default build/test path | GR-SOL-R1 | Open |
| `verify_batch` | Verify expected root against stored root | Read-only semantics, no signer required | Typed `batch` account enforces owner/type | No mutability/CPI issues | No open issues | OK |
| `authorize_anchor` | Create authorized-anchor PDA | `authority` signer + `state.authority == authority.key()` | PDA seeded by `new_anchor`; bump persisted | No CPI; expected mutable init | Includes explicit non-default anchor guard | OK |
| `revoke_anchor` | Revoke authorized anchor | `authority` signer + same authority constraint | PDA seed/bump verified; account closed to authority | No CPI; expected mutability | No open issues | OK |
| `pause` | Set paused flag | `authority` signer + same authority constraint | State PDA seed/bump verified | No CPI; expected mutability | No open issues | OK |
| `unpause` | Clear paused flag | Same as `pause` | Same as `pause` | Same as `pause` | No open issues | OK |

## Global Control Checklist

| Control Area | Result | Notes |
|---|---|---|
| Privileged signer checks | Pass | Implemented for all privileged instructions; `store_batch` now enforces explicit runtime authz. |
| PDA seed+bump verification | Pass | Deterministic seeds/bump checks used for `state`, `batch`, and `authorized_anchor`. |
| Owner validation | Pass | `Account<'info, T>` typed accounts enforce owner/type checks in Anchor. |
| Reinitialization protection | Pass | `init` on deterministic PDAs prevents duplicate reinit for existing seeds. |
| CPI safety | Pass (current module) | No arbitrary external CPI target in reviewed default path. |
| Arithmetic safety | Pass | Checked arithmetic now used for cumulative counters. |
| Upgrade authority governance | Not verifiable from source | Must be verified from deployment metadata (`solana program show --programs`). |
| Feature-gated path completeness | Needs work | See GR-SOL-R1. |
| Test coverage for security invariants | Needs work | See GR-SOL-R2. |

## Open Findings

### GR-SOL-R1 (Medium) - Compressed path is not currently buildable/reviewable

- Evidence:
  - `store_batch_compressed` is gated by `#[cfg(feature = "compressed-nfts")]` in `contracts/solana/programs/guardrail/src/lib.rs:81`.
  - `contracts/solana/programs/guardrail/Cargo.toml` does not define `compressed-nfts` in `[features]`.
  - Referenced types (`StoreBatchCompressed`, `BatchCompressed`) are not defined in `contracts/solana/programs/guardrail/src/lib.rs`.
- Risk: If this feature is later enabled ad hoc, behavior and security controls are not currently testable/reviewable in this repository state.
- Remediation:
  - Either remove this dormant path for now, or
  - Fully implement it (feature declaration, account/event types, explicit tests, and docs) before enabling.

### GR-SOL-R2 (Medium) - Missing Anchor tests for critical authz gates

- Evidence:
  - `contracts/solana` currently has no Anchor test suite files.
- Risk: High-value invariants (unauthorized anchor rejection, pause gate enforcement, revoke behavior) are not regression-tested.
- Remediation:
  - Add program tests for:
    - unauthorized signer rejected in `store_batch`
    - paused state blocks anchoring
    - authorize/revoke lifecycle correctness
    - duplicate `batch_id` init failure path

### GR-SOL-R3 (Low) - Program ID config drift risk

- Evidence:
  - `declare_id!` in `contracts/solana/programs/guardrail/src/lib.rs:3` differs from placeholder IDs in `contracts/solana/Anchor.toml`.
- Risk: Operational mistakes during deploy/test (wrong program ID wiring) can break verification workflows or cause operator confusion.
- Remediation:
  - Align `Anchor.toml` program IDs with the intended deployed program ID(s), or document placeholders clearly and gate deployment scripts on explicit ID injection.

## Closed Findings From Prior Draft

| Prior Finding | Current State | Evidence |
|---|---|---|
| GR-SOL-001: `store_batch` auth bypass | Closed | `require!(is_authority || is_authorized, ...)` in `contracts/solana/programs/guardrail/src/lib.rs:40` |
| GR-SOL-002: Missing `event_count > 0` | Closed | `require!(event_count > 0, ...)` in `contracts/solana/programs/guardrail/src/lib.rs:35` |
| GR-SOL-003: Unchecked counter arithmetic | Closed | `checked_add` for both counters in `contracts/solana/programs/guardrail/src/lib.rs:52` and `contracts/solana/programs/guardrail/src/lib.rs:56` |
| GR-SOL-005: `new_anchor` default key hygiene | Closed | Non-default guard in `contracts/solana/programs/guardrail/src/lib.rs:153` |

## Next Actions

1. Implement or remove the compressed path before external audit scoping.
2. Add Anchor tests for authz, pause, and revocation invariants.
3. Record deployed upgrade-authority evidence and final program IDs alongside this checklist.
