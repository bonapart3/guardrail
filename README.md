# GuardRail

GuardRail is an authorization checkpoint for financial actions initiated by
automated systems. A caller submits an action for a policy decision:

- `ALLOW` — the policy evaluation did not require a denial or human review.
- `REQUIRE_APPROVAL` — a configured human approval is required.
- `DENY` — the policy evaluation rejected the action.

The purpose is to decide whether a described action should proceed—not to make
an AI agent generally safer.

> **Important: this repository is pre-production software.** The current API
> returns a decision; it does not provide an executor-enforced, short-lived,
> single-use authorization for the exact transaction. A caller can receive
> `ALLOW` and still execute a different action outside GuardRail. Do not treat
> the current system as a production control for real funds or route mainnet
> funds through it.

## What GuardRail is—and is not

The intended product boundary is narrow: evaluate an agent-initiated financial
action, request a human decision when policy requires it, and keep a durable
record of the decision.

GuardRail is not an LLM safety layer, custody provider, key manager, KYC suite,
or blockchain analytics product. The repository contains additional identity,
credential, blockchain anchoring, and trust-score code; their presence does
not make those the core product or mean they are required for the authorization
flow.

## How the current flow works

```text
Caller
  │  POST /api/v1/check
  ▼
API gateway ── authenticates caller and routes request
  ▼
Policy engine ── loads identity and credentials, evaluates active policies
  ├── writes a policy decision
  ├── creates pending approval records for REQUIRE_APPROVAL
  └── attempts to record an audit event
  ▼
Caller receives decision and reasons
```

For `REQUIRE_APPROVAL`, an operator can review and approve or reject the
pending record in the console. In the current implementation, changing that
record does not execute a transaction or issue an authorization that a wallet
must enforce. The integrating system remains responsible for what happens
after it receives a decision.

### Example request

```http
POST /api/v1/check
Content-Type: application/json
X-API-Key: <api-key>
```

```json
{
  "identity_id": "00000000-0000-0000-0000-000000000001",
  "action": {
    "action_type": "WITHDRAWAL",
    "amount": "250000",
    "asset": "USDC",
    "target_address": "0x...",
    "metadata": {}
  },
  "context": {
    "timestamp": "2026-01-01T12:00:00Z",
    "metadata": {}
  }
}
```

The response uses the standard API envelope and includes a decision ID,
decision, reasons, required approvers, policy information, and evaluation
time. See `backend/shared/src/types.rs` for the request and response types.

## What is implemented and what remains

This repository currently includes:

- An API gateway with API-key/JWT authentication and service routing.
- A policy service that evaluates Rego policies and supports policy
  simulation.
- Identity and credential records used as policy input.
- A human approval queue with role checks, expiry, approve, and reject
  operations.
- Decision records, an event ledger, and optional Ethereum/Solana anchoring.
- A web console and Python and TypeScript SDKs.

The intended security boundary is stronger than the current implementation.
For GuardRail to prevent bypass, an executor or wallet integration must verify
and consume an authorization bound to the exact canonical action, identity,
policy version, expiry, and one-time nonce. The current `/api/v1/check`
response is not that authorization. Check-action idempotency helps make
repeated API requests consistent; it is not replay protection at a transaction
executor.

Other gaps to resolve before making stronger security claims include fail-closed
behavior for missing or non-matching policies, durable audit guarantees when a
downstream service is unavailable, and a tested end-to-end executor
integration. These are engineering requirements, not capabilities established
by the presence of related files or design notes.

## Repository map

| Path | Responsibility |
|---|---|
| `backend/api-gateway/` | Public API, caller authentication, rate limiting, routing |
| `backend/policy-engine/` | Policy CRUD, evaluation, `/api/v1/check`, approvals |
| `backend/identity-service/` | Identity, key, and credential records |
| `backend/movement-ledger/` | Event history, hash chain, verification, export |
| `backend/chain-anchor/` | Optional anchoring of event batches to chains |
| `backend/shared/` | Shared Rust request, decision, identity, and event types |
| `frontend/` | Next.js operator console, including the approval queue |
| `sdk/python/`, `sdk/typescript/` | Client libraries and integration examples |
| `supabase/migrations/` | PostgreSQL schema and migrations |
| `contracts/` | Ethereum and Solana anchoring-related contracts/program |
| `docs/` | Architecture, deployment, security, and hardening material |

The backend is a Rust Cargo workspace defined in the root `Cargo.toml`.
Each service has its own `src/main.rs`; the policy engine also has a library
module for evaluation support.

## Reading path

To understand the actual decision flow, read:

1. `backend/shared/src/types.rs` — the domain types and API data shapes.
2. `backend/api-gateway/src/main.rs` — authentication and gateway routing.
3. `backend/policy-engine/src/main.rs` — policy evaluation and approval logic.
4. `backend/policy-engine/policy-packs/withdrawal_tiers.rego` — an example
   policy pack. Its presence does not prove that it is installed or active.
5. `backend/movement-ledger/src/main.rs` — how events are recorded and
   verified.
6. `sdk/python/examples/ai_trading_bot.py` — a caller example; it displays the
   decision but does not execute or enforce a transaction.

For the intended, narrower product direction, see
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and
[`docs/PRODUCTION_HARDENING_CHECKLIST.md`](docs/PRODUCTION_HARDENING_CHECKLIST.md)
with the caveat that these documents also describe broader or aspirational
work. Treat implementation code and test results as evidence of current
behavior.

## Local development

The repository's Docker-based startup script uses the Compose configuration
under `infrastructure/`:

```bash
./scripts/start.sh --docker
```

The script creates `.env` from `.env.example` if needed. The default local
console is at `http://localhost:3010`; the API gateway is at
`http://localhost:3000`. To stop the local stack:

```bash
./scripts/stop.sh
```

Run the backend test and lint checks with:

```bash
./scripts/test.sh backend
```

The full test script also includes frontend, SDK, and contract checks; some
optional contract tooling may be skipped if it is not installed. These checks
do not establish production readiness or prove executor enforcement.

## Security and readiness

Before any real-funds use, the system needs an independent security review,
operational drills, and an end-to-end integration that proves the executor
will execute only the exact authorized action—and will fail closed if policy,
approval, or authorization verification is unavailable. The current repository
does not yet establish those guarantees.

For vulnerability reporting, see [SECURITY.md](SECURITY.md). For the detailed
hardening status and audit preparation, start with
[`docs/PRODUCTION_HARDENING_CHECKLIST.md`](docs/PRODUCTION_HARDENING_CHECKLIST.md)
and [`docs/AUDIT_HANDBOOK.md`](docs/AUDIT_HANDBOOK.md).
