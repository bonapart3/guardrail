# Security Testing Guide

## Overview

GuardRail uses three advanced security testing techniques to catch bugs that traditional tests miss:

1. **Miri** - Detects undefined behavior and memory safety issues
2. **Fuzzing** - Discovers edge cases through randomized testing
3. **OPA/Rego policy testing** - Verifies policy packs and bypass scenarios with coverage gates

---

## What is Miri?

**Miri** is like a super-strict code reviewer that checks your Rust code for memory safety violations.

### What It Does

- Runs your tests in a special interpreter
- Detects bugs like:
  - **Use-after-free**: Accessing memory that's been deallocated
  - **Buffer overflows**: Writing past the end of an array
  - **Data races**: Multiple threads accessing the same data unsafely
  - **Uninitialized memory**: Reading values before they're set

### Example: What Miri Catches

```rust
// ❌ BAD: This compiles but is undefined behavior
let mut vec = vec![1, 2, 3];
let ptr = vec.as_ptr();
vec.push(4); // This might reallocate, invalidating ptr
unsafe {
    println!("{}", *ptr); // Use-after-free! Miri catches this
}
```

### How to Run Miri

```bash
# Install (one-time)
rustup +nightly component add miri

# Run on a specific package
cd backend
cargo +nightly miri test --package identity-service

# Run on all tests
cargo +nightly miri test
```

### When to Use Miri

- ✅ Before merging PRs (runs automatically in CI)
- ✅ When writing `unsafe` code
- ✅ When debugging mysterious crashes
- ❌ Not needed for production builds (it's a dev tool)

---

## What is Fuzzing?

**Fuzzing** is automated testing that throws millions of random inputs at your code to find crashes.

### What It Does

- Generates random/malformed inputs
- Feeds them to your functions
- Detects:
  - **Panics**: Code that crashes unexpectedly
  - **Assertion failures**: Violated invariants
  - **Hangs**: Infinite loops
  - **Memory leaks**: Unbounded memory growth

### Example: What Fuzzing Catches

```rust
// ❌ BAD: This panics on malformed input
fn parse_amount(s: &str) -> f64 {
    s.parse().unwrap() // Panics if s is not a valid number!
}

// ✅ GOOD: Fuzzing would find this, so we fix it
fn parse_amount_safe(s: &str) -> Option<f64> {
    s.parse().ok() // Returns None instead of panicking
}
```

### How to Run Fuzzing

```bash
# Install (one-time)
cargo install cargo-fuzz

# Run a specific fuzz target for 5 minutes
cd backend/fuzz
cargo fuzz run policy_eval -- -max_total_time=300

# Run all fuzz targets
cargo fuzz run policy_eval -- -max_total_time=300
cargo fuzz run solana_anchor -- -max_total_time=300
cargo fuzz run vc_verification -- -max_total_time=300
```

### Our Fuzz Targets

#### 1. `policy_eval` - Policy Engine Fuzzing

**What it tests**: Policy evaluation with random JSON inputs

```bash
cargo fuzz run policy_eval
```

**Example inputs it generates**:

- `{"action": {"type": "WITHDRAWAL", "amount": "999999999999999"}}`
- `{"identity_id": "not-a-uuid"}`
- `{"action": {"type": "\u0000\u0000\u0000"}}`

**What it catches**: Panics in JSON parsing, amount parsing, UUID validation

#### 2. `solana_anchor` - Blockchain Anchoring Fuzzing

**What it tests**: Solana batch anchoring with random byte inputs

```bash
cargo fuzz run solana_anchor
```

**Example inputs it generates**:

- Merkle roots that aren't 32 bytes
- Event counts of 0 or 4 billion
- Invalid UUID batch IDs

**What it catches**: Assertion failures, overflow panics, invalid hex encoding

#### 3. `vc_verification` - Verifiable Credential Fuzzing

**What it tests**: VC verification with malformed credentials

```bash
cargo fuzz run vc_verification
```

**Example inputs it generates**:

- `{"issuer": "did::::::"}`
- `{"@context": null}`
- Credentials with missing required fields

**What it catches**: DID parsing errors, missing field panics

---

## Real-World Example: How Fuzzing Saved Us

### The Bug

Our Solana anchoring code had this:

```rust
pub fn anchor_batch(merkle_root: &str, event_count: u32) -> Result<()> {
    let root_bytes = hex::decode(merkle_root)?; // ❌ Panics on odd-length hex
    assert_eq!(root_bytes.len(), 32); // ❌ Panics if not 32 bytes
    // ...
}
```

### What Fuzzing Found

After 30 seconds, fuzzing generated:

- `merkle_root = "abc"` → Panic! (odd-length hex)
- `merkle_root = "00"` → Panic! (not 32 bytes)

### The Fix

```rust
pub fn anchor_batch(merkle_root: &str, event_count: u32) -> Result<()> {
    if merkle_root.len() != 64 {
        return Err(anyhow!("Merkle root must be 64 hex chars"));
    }
    let root_bytes = hex::decode(merkle_root)
        .context("Invalid hex encoding")?;
    debug_assert_eq!(root_bytes.len(), 32);
    // ...
}
```

---

## CI/CD Integration

Both Miri and fuzzing run automatically on every PR via `.github/workflows/security.yml`:

```yaml
# Runs on every push/PR
jobs:
  miri:
    - cargo miri test --package identity-service
    - cargo miri test --package policy-engine
  
  fuzz:
    - cargo fuzz run policy_eval -- -max_total_time=300
    - cargo fuzz run solana_anchor -- -max_total_time=300
```

### What Happens in CI

1. **Push code** → GitHub Actions triggers
2. **Miri runs** → Catches undefined behavior (fails build if found)
3. **Fuzzing runs** → 5 minutes per target (uploads crash artifacts if found)
4. **Clippy runs** → Linting checks
5. **Audit runs** → Dependency vulnerability scan

---

## Performance Impact

### Miri

- **Build time**: +30 seconds per package
- **Runtime overhead**: None (dev-only tool)
- **When it runs**: Only in CI and local testing

### Fuzzing

- **CI time**: 15 minutes total (3 targets × 5 min each)
- **Runtime overhead**: None (dev-only tool)
- **When it runs**: Only in CI and local testing

### Production Builds

- ✅ **Zero overhead** - These tools don't run in production
- ✅ **No bloat** - No code added to release binaries
- ✅ **Same performance** - Optimizations unchanged

---

## When to Add New Fuzz Targets

Add a new fuzz target when you:

1. **Parse external input** (JSON, hex, base64, etc.)
2. **Handle untrusted data** (user uploads, API requests)
3. **Implement crypto** (hashing, signing, verification)
4. **Write unsafe code** (raw pointers, FFI)

### Template for New Fuzz Target

```rust
// backend/fuzz/fuzz_targets/my_new_target.rs
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Your fuzzing logic here
    if let Ok(input) = parse_input(data) {
        let _ = my_function(input);
    }
});
```

Then add to `backend/fuzz/Cargo.toml`:

```toml
[[bin]]
name = "my_new_target"
path = "fuzz_targets/my_new_target.rs"
```

---

## Debugging Fuzzing Crashes

If fuzzing finds a crash:

```bash
# 1. Download the crash artifact from CI
# (GitHub Actions uploads to "fuzz-artifacts")

# 2. Reproduce locally
cargo fuzz run policy_eval crash-file

# 3. Debug with more info
RUST_BACKTRACE=1 cargo fuzz run policy_eval crash-file

# 4. Minimize the crash input
cargo fuzz cmin policy_eval
```

---

## FAQ

### Q: Do I need to install anything?

**A**: Only if running locally. CI handles it automatically.

```bash
# For Miri
rustup +nightly component add miri

# For fuzzing
cargo install cargo-fuzz
```

### Q: How long should I fuzz?

**A**:

- **Quick check**: 1 minute (`-max_total_time=60`)
- **CI**: 5 minutes (current setting)
- **Deep dive**: 1 hour+ (overnight on dedicated machine)

### Q: What if Miri is too slow?

**A**: Run on specific packages only:

```bash
cargo miri test --package identity-service  # Fast
cargo miri test                              # Slow (all packages)
```

### Q: Can fuzzing find all bugs?

**A**: No, but it finds bugs humans miss:

- ✅ Parsing errors, panics, crashes
- ✅ Edge cases (empty strings, huge numbers)
- ❌ Logic bugs (wrong calculation, incorrect business logic)

---

## Summary

| Tool | What It Catches | When to Use | Overhead |
|------|----------------|-------------|----------|
| **Miri** | Memory safety violations | Before merging PRs | None (dev-only) |
| **Fuzzing** | Crashes on random inputs | Continuously in CI | None (dev-only) |
| **Clippy** | Code quality issues | Every commit | None (dev-only) |
| **Audit** | Dependency vulnerabilities | Weekly | None (dev-only) |

**Bottom line**: These tools make GuardRail more secure without slowing down production. They run automatically in CI, so you don't have to think about them!

---

## OPA/Rego Policy Pack Checks

The policy engine depends on Rego packs under `backend/policy-engine/policy-packs/`. Each pack now has a paired `_test.rego` suite in `backend/policy-engine/policy-packs/tests/`.

Run all policy checks (format, lint, tests, coverage):

```bash
bash scripts/security/run_rego_policy_checks.sh
```

What this enforces:

- `opa fmt --fail` on each policy and test file
- `regal lint` across packs/tests
- `opa test --coverage --threshold 90` per pack
