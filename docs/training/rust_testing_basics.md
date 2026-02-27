# Rust Testing Basics

> Your personal quick-reference for how testing works in this codebase.

## The 3-Line Version

```rust
#[cfg(test)]     // Only compile this block during `cargo test`
mod tests {
    use super::*; // Import everything from the parent module

    #[test]       // This function is a test case
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}
```

That's it. That's a Rust test.

---

## Where Tests Live

Rust has **two** places for tests:

### 1. Inline Tests (unit tests)

Live in the **same file** as the code. They can access **private** functions.

```rust
// src/crypto.rs
fn secret_internal_function() -> i32 { 42 }

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_secret_function() {
        // This works because we're in the same module
        assert_eq!(secret_internal_function(), 42);
    }
}
```

### 2. Integration Tests

Live in the `tests/` directory at the crate root. They can only access **public** functions — they test your code the way an external user would.

```
my-crate/
├── src/
│   └── main.rs       # Your code
└── tests/
    └── integration.rs # Tests your public API
```

---

## Key Assertions

| Macro | What It Does | When to Use |
|-------|-------------|-------------|
| `assert!(expr)` | Fails if `expr` is false | Boolean checks |
| `assert_eq!(a, b)` | Fails if `a != b`, shows both | Comparing values |
| `assert_ne!(a, b)` | Fails if `a == b` | Proving difference |
| `assert!(cond, "message {}", var)` | Same as assert but with custom message | Better error messages |

---

## Running Tests

```bash
# Run everything
cargo test --workspace

# Run one crate's tests
cargo test -p guardrail-shared

# Run tests matching a name
cargo test merkle

# Show println! output (hidden by default on pass)
cargo test -- --nocapture

# Run a specific test
cargo test test_wrong_secret_rejects_signature
```

---

## Async Tests

For anything that touches a database, HTTP, or Redis:

```rust
#[tokio::test]  // Instead of #[test]
async fn test_db_query() {
    let pool = setup_db().await;
    let result = sqlx::query!("SELECT 1 as val").fetch_one(&pool).await.unwrap();
    assert_eq!(result.val, 1);
}
```

---

## Property-Based Tests (proptest)

Instead of writing specific test cases, you describe **what properties should always hold**, and `proptest` generates thousands of random inputs:

```rust
use proptest::prelude::*;

proptest! {
    #[test]
    fn signing_always_roundtrips(
        body in ".*",           // Any string
        ts in 0..i64::MAX,     // Any timestamp
    ) {
        let sig = sign("secret", &body, ts);
        prop_assert!(verify("secret", &body, ts, &sig));
    }
}
```

This is how you found that your policy engine doesn't crash on deeply nested JSON — proptest generated inputs you'd never think to write by hand.

---

## What GuardRail Has Now

| File | Tests | What They Cover |
|------|-------|----------------|
| `shared/src/crypto.rs` | 17 | HMAC signing, hash chains, Merkle trees, edge cases |
| `policy-engine/src/fuzz_tests.rs` | 4 | Random JSON, nested objects, extreme numbers |
| `policy-engine/src/integration_tests.rs` | 1 | Full check endpoint with testcontainers |
| `identity-service/src/tests.rs` | 3 | Health, CRUD, auth rejection |
| `movement-ledger/src/main.rs` | 2 | Hash chain tamper detection, Merkle proofs |
