# GuardRail: Consoldiated Binary Demo Script

**Goal:** Demonstrate the high-performance Rust binary `guardraild` enforcing policies and creating audit trails without a frontend or complex microservices.

**Prerequisites:**

- `guardraild` running (`cargo run -p guardraild`)
- `curl` or similar HTTP client installed.

**Structure:**

1.  **Setup (0-10s):** Initialize a strict policy via API.
2.  **The Attack (10-30s):** Simulate a "Rogue Agent" transaction via API.
3.  **The Defense (30-45s):** Show the immediate rejection and policy reason.
4.  **The Evidence (45-60s):** Query the ledger to show the cryptographically anchored event.

---

## 🎬 Step 1: Define the Policy (The Law)
**Action:** Administrator sets a rule: *No transfers over $1,000 without approval.*

```bash
curl -X POST http://localhost:3005/api/v1/policies \
  -H "Content-Type: application/json" \
  -d '{
    "name": "limit_transfers",
    "description": "Deny transfers > 1000",
    "rego_source": "package guardrail\ndefault allow = false\ndeny[msg] { input.action.amount > 1000; msg = \"Transfer exceeds limit\" }"
  }'
```

**Output:**
```json
{
  "status": "success",
  "data": { "id": "...", "version": "1.0.0", "is_active": true }
}
```

---

## 🎬 Step 2: The Rogue Agent (The Violation)
**Action:** An automated script tries to move $50,000.

```bash
curl -X POST http://localhost:3005/api/v1/check \
  -H "Content-Type: application/json" \
  -d '{
    "identity_id": "123e4567-e89b-12d3-a456-426614174000",
    "action": {
      "action_type": "transfer",
      "amount": 50000,
      "currency": "USDC"
    },
    "context": {
      "ip_address": "10.0.0.1"
    }
  }'
```

**Output:**
```json
{
  "status": "success",
  "data": {
    "decision": "Deny",
    "reasons": ["Transfer exceeds limit"]
  }
}
```

---

## 🎬 Step 3: The Audit Trail (The Proof)
**Action:** Verify the event was recorded and anchored.

```bash
curl http://localhost:3005/api/v1/events
```

**Output:**
```json
{
  "status": "success",
  "data": {
    "items": [
      {
        "event_hash": "a1b2c3d4...", 
        "payload": { "decision": "Deny", ... }
      }
    ]
  }
}
```

**Conclusion:** 
GuardRail intercepted the risk at the protocol level (Rust binary), enforcing safety with <1ms latency and perfect auditability.
