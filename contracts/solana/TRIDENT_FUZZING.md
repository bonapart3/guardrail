# Formalized Fuzz Paths via Trident

This document formalizes the invariants and state transitions for the GuardRail Solana Anchor program (`guardrail/contracts/solana/programs/guardrail`). These paths will be tested using the [Trident](https://ackee.xyz/trident) fuzzing framework.

## Fuzzing Setup instructions

Once Trident is installed locally (`cargo install trident-cli`), run `trident init` within the `contracts/solana` workspace. A standard fuzz test suite will map the following formalized invariants to Trident instruction sequences.

## 1. High-Level Invariants

The fuzzer must assert that the following properties hold true across arbitrary, randomly generated instruction sequences:

1. **Paused State Rejection:** If `ProgramState.paused == true`, no `store_batch` or `store_batch_compressed` instructions can succeed, regardless of who signs them.
2. **Monotonically Increasing Counters:** `total_batches` and `total_events` must strictly increase or remain unchanged for any valid transaction. They must never decrease.
3. **Authorization Isolation:** Any account attempting to execute `store_batch` must either be exactly `ProgramState.authority` OR hold an active `AuthorizedAnchor` PDA. Any other signer MUST be rejected with `GuardRailError::Unauthorized`.
4. **Unique Batch Initialization:** Two batches with the same `batch_id` must never successfully initialize. The PDA initialization constraint enforces this, but fuzzing must ensure no bypass exists.

## 2. Fuzzing Target State Transitions

### `Initialize`

* **Input constraints**: Random initial authority pubkey.
* **Fuzz goals**: Ensure re-initialization of the program state always returns an `AlreadyInitialized` or Seed mismatch error.

### `StoreBatch`

* **Input variables**: `batch_id` ([u8; 16]), `merkle_root` ([u8; 32]), `event_count` (u32).
* **Fuzzer actions**:
  * Mutate `event_count` (0, max, random).
  * Mutate signers (Authority, Authorized Anchor, Random Unrelated Keypair).
  * Mutate state (Paused, Unpaused).
* **Expected Invariants**:
  * Must `fail` if `event_count == 0` or `>= 1_000_000`.
  * Must `fail` if `merkle_root` is all zeros.
  * Must `fail` if signer does not satisfy Auth isolation.

### `AuthorizeAnchor` & `RevokeAnchor`

* **Input variables**: Target anchor pubkey.
* **Fuzzer actions**:
  * Authorize and immediately Revoke a random key.
  * Attempt to anchor using a Revoked key.
* **Expected Invariants**:
  * Once revoked, the key acts identically to a random unrelated key, failing at the `store_batch` authorization gate.
  * Only `ProgramState.authority` can authorize/revoke. Operations signed by other keys must fail.

## 3. Account Constraint Tests

Trident utilizes a pseudo-random account provider. The fuzzer will inject spoofed `state` and `authorized_anchor` PDAs using incorrect bumps and seeds to verify that Anchor's underlying macro constraint checking completely blocks state substitution.
