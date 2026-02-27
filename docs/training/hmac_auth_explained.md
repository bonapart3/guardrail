# HMAC Authentication Explained

> How GuardRail services prove to each other that requests are real and untampered.

## The Problem

Your API Gateway sends a request to the Policy Engine: *"Check if this user can transfer $50,000."*

How does the Policy Engine know this request actually came from the API Gateway and not an attacker on the network?

---

## The Solution: HMAC-SHA256

HMAC = **H**ash-based **M**essage **A**uthentication **C**ode

Both services share a secret key. The sender:

1. Takes the request details (method, path, body, timestamp)
2. Combines them into a signing payload
3. Computes HMAC-SHA256 with the shared secret
4. Sends the signature in a header

The receiver:

1. Reconstructs the same payload from the received request
2. Computes HMAC-SHA256 with the same shared secret
3. Compares — if signatures match, the request is authentic and unmodified

---

## What Gets Signed

```
POST                              ← HTTP method (uppercased)
/api/v1/check                     ← Path
page=1                            ← Query string (or empty)
1700000000                        ← Unix timestamp
{"identity_id":"...","action":..} ← Request body
uid=user-1\nrole=admin\norg=org-1 ← Actor context (who triggered this)
```

All joined with `\n` into one string, then HMAC'd.

---

## The Headers

| Header | What It Contains |
|--------|-----------------|
| `x-service-signature` | The HMAC-SHA256 hex string |
| `x-service-timestamp` | Unix timestamp when request was signed |
| `x-authenticated-user-id` | The human/bot that triggered the action |
| `x-authenticated-user-role` | Their role (admin, operator, etc.) |
| `x-authenticated-org-id` | Their organization |

---

## Where This Lives

### Signing (sender side)

```rust
// backend/shared/src/crypto.rs
pub fn sign_service_request_with_context(
    secret: &str,       // Shared secret between services
    method: &str,       // "POST"
    path: &str,         // "/api/v1/check"
    query: Option<&str>,
    timestamp: i64,     // Current unix timestamp
    body: &str,         // JSON body
    actor_context: Option<&str>,
) -> String            // Returns hex-encoded HMAC
```

### Verification (receiver side)

```rust
pub fn verify_service_request_signature_with_context(
    secret: &str,
    method: &str,
    path: &str,
    query: Option<&str>,
    timestamp: i64,
    body: &str,
    actor_context: Option<&str>,
    signature_hex: &str,  // The signature from the header
) -> bool                 // true = verified, false = rejected
```

### Middleware (every service has this)

Each service has an `internal_service_auth_middleware` function that:

1. Extracts headers
2. Checks timestamp isn't too old (prevents replay attacks)
3. Verifies the HMAC signature
4. Rejects with 401 if anything fails

---

## Security Properties

| Attack | How HMAC Prevents It |
|--------|---------------------|
| **Forgery** | Attacker doesn't know the secret, can't compute valid HMAC |
| **Tampering** | Changing ANY byte of the request changes the HMAC |
| **Replay** | Timestamp is included — old requests are rejected (300sec window) |
| **User impersonation** | Actor context (user/role/org) is part of the signed payload |

---

## Why HMAC Instead of mTLS?

The docs originally said "mTLS" (mutual TLS), but the actual implementation uses HMAC. Both are valid:

| | HMAC | mTLS |
|---|------|------|
| Setup complexity | Low (share a secret) | High (PKI, cert management) |
| Request-level integrity | ✅ Signs the body | ❌ Only authenticates the connection |
| Certificate rotation | N/A | Required, operationally complex |
| Performance | Fast (one hash) | Slower (TLS handshake) |

HMAC is arguably **better** for this use case because it signs the actual request content, not just the TLS channel. mTLS proves "I am the API Gateway" but not "this specific request body hasn't been modified."

---

## The Shared Secret

- **Dev/local**: Falls back to a hardcoded dev secret (see `DEV_SERVICE_AUTH_SECRET_FALLBACK`)
- **Production**: Must be set via `SERVICE_AUTH_SECRET` env var, minimum 32 characters
- **Enforcement**: Code refuses to start in production mode without a proper secret
