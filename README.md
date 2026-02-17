# Veridicus-GuardRails

**Risk and control layer for AI and automated trading systems that touch real money.**

Veridicus gives desks, platforms, and AI agents a KYC-backed identity, policy-driven approvals, and tamper-proof audit trails for all crypto transactions.

As AI agents start moving real assets, Veridicus ensures no bot or script can move funds outside of policy — or without the right human sign-off.

### Who This Is For

- Exchange and trading-desk risk teams already automating flows
- Crypto-native prop shops and market-makers running bots that move size
- RWA, payments, and custody platforms with programmatic money movement

### What It Prevents

- A rogue AI agent draining a treasury wallet
- A bot exceeding daily risk limits without human approval
- Withdrawals skipping KYC or policy review — with cryptographic proof

### Why This Is Different

- AI/agent governance tied directly to financial actions (not a generic AI firewall)
- Digital-asset controls and KYC-aware policies out of the box
- Tamper-evident audit trails with on-chain anchoring to prove every decision

### Core Architecture

1. **Identity Layer** - Unified identity management for humans, AI agents, and organizations; optional BBS+ Verifiable Credentials for privacy-preserving KYC (selective disclosure)
2. **Policy Engine** - In-process Rego evaluation (regorus) with optional in-process WASM (Wasmtime) for sandboxed policies; real-time decisions, no separate OPA binary
3. **Movement Ledger** - Append-only, hash-chained audit trail with blockchain anchoring (Solana default; Base optional)

### Key Capabilities

- **Policy-Based Control**: Define complex rules in Rego (same as Kubernetes, Netflix, Uber)
- **In-Process WASM (optional)**: Load pre-compiled Rego→WASM via `POLICY_WASM_PATH`; fuel cap, zero host functions, memory wipe; fallback to regorus
- **Privacy-Preserving Credentials**: BBS+ VCs and `POST /identities/:id/credentials/policy-attributes` with optional Verifiable Presentation so Rego sees only minimal claims
- **Multi-Signer Approvals**: Route high-risk actions to human reviewers
- **Tamper-Evident Logs**: Hash-chained events with Merkle proofs; **verify-proof** API and offline CLI for auditors
- **Anchoring**: Solana-first (Base off by default); batch Merkle roots; optional Solana compression path (feature-gated)
- **Agent Guardrails**: Per-agent identities, credentials, and policies that distinguish human vs AI-initiated actions
- **Policy Packs (ready-made Rego)**: Tiered withdrawal limits per KYC level, 4/6-eyes for large transfers, sanctions/blocklist hooks
- **Kill Switch & Freezes**: Emergency stop for specific identities, wallets, or asset types
- **Real-Time Decisions**: Sub-10ms policy evaluation at scale

## Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                         API Gateway (3000)                          │
│                    JWT/API Key Auth • Rate Limiting                 │
└────────────────────────────────┬────────────────────────────────────┘
                                 │
        ┌────────────────────────┼────────────────────────┐
        ▼                        ▼                        ▼
┌───────────────┐      ┌─────────────────┐      ┌─────────────────┐
│   Identity    │      │  Policy Engine  │      │ Movement Ledger │
│  Service (1)  │      │      (2)        │      │      (3)        │
│               │      │                 │      │                 │
│ • Identities  │◄────►│ • Rego / WASM   │◄────►│ • Event Store   │
│ • Keys/VCs    │      │ • Policy CRUD   │      │ • Hash Chain    │
│ • Policy Attrs│      │ • Simulation    │      │ • Merkle Proofs │
└───────────────┘      └─────────────────┘      └────────┬────────┘
                                                         │
                                                         ▼
                                               ┌─────────────────┐
                                               │  Chain Anchor   │
                                               │      (4)        │
                                               │ • Batch Commits │
                                               │ • Solana (default) │
                                               │ • verify-proof  │
                                               └─────────────────┘
```

## Quick Start

### Prerequisites

- Docker & Docker Compose
- Rust 1.75+ (for local backend development)
- Node.js 20+ (for local frontend development)

### One-Command Start

```bash
# Clone and enter project
cd guardrail

# Start everything with one command
./scripts/start.sh

# Or use Docker for all services
./scripts/start.sh --docker
```

### Manual Setup

```bash
# Copy environment file
cp .env.example .env

# Start infrastructure (Postgres, Redis)
docker-compose up -d postgres redis

# Run database migrations
psql $DATABASE_URL < scripts/init.sql

# Start backend (in separate terminals or use docker-compose)
cd backend
cargo run --bin api-gateway
cargo run --bin identity-service
cargo run --bin policy-engine
cargo run --bin movement-ledger
cargo run --bin chain-anchor

# Start frontend
cd ../frontend && npm install && npm run dev
```

### Optional: Policy Engine with WASM

To use in-process WASM instead of regorus (e.g. for stricter sandboxing):

```bash
# Build policy to WASM (OPA; run from repo root)
opa build -t wasm -e data.guardrail -o policy.wasm policy.rego

# Run policy-engine with WASM (env only; no new toggles)
export POLICY_WASM_PATH=./policy.wasm
cargo run -p policy-engine --features wasm-policies
```

If `POLICY_WASM_PATH` is unset, the engine uses regorus (default).

### Optional: Hardening features (compile-time)

```bash
# Build with all hardening features (CI verifies on ubuntu-latest)
cargo build -p policy-engine --features wasm-policies
cargo build -p identity-service --features vc-credentials
cargo build -p chain-anchor --features compressed-nfts
```

### Useful Commands

```bash
./scripts/start.sh          # Start all services
./scripts/start.sh --docker # Start with Docker
./scripts/stop.sh           # Stop all services
./scripts/logs.sh           # View all logs
./scripts/logs.sh policy    # View policy engine logs

# Offline Merkle proof verification (auditors; no DB)
cargo run -p chain-anchor -- verify-proof --event-hash <HASH> --merkle-root <ROOT> --proof '<JSON>'
```

### Development Credentials

> **⚠️ For local development only.** These must be changed before any non-local deployment.
>
> Set `ADMIN_EMAIL` and `ADMIN_PASSWORD` in your `.env` file.
>
## Project Structure

```
guardrail/
├── backend/
│   ├── guardraild/           # Consolidated monolith binary
│   ├── shared/               # Common types, errors, crypto (Merkle proofs)
│   ├── identity-service/     # Identity CRUD, keys, credentials, VC (lib crate)
│   ├── policy-engine/        # Rego (regorus) + optional WASM (lib crate)
│   ├── movement-ledger/      # Event sourcing, hash chains (lib crate)
│   ├── chain-anchor/         # Anchoring, verify-proof API + CLI (lib crate)
│   └── fuzz/                 # Fuzz targets (policy_eval, solana_anchor, vc_verification)
├── contracts/
│   ├── ethereum/             # Solidity contracts (Base L2)
│   └── solana/               # Anchor programs
├── sdk/
│   ├── typescript/           # TypeScript SDK
│   └── python/               # Python SDK
├── security/                 # Security scanners and validation scripts
├── infrastructure/
│   └── docker-compose.yml    # Local dev environment
├── scripts/
│   └── init.sql              # Database schema
└── docs/
    ├── ARCHITECTURE.md        # System architecture
    ├── DEPLOYMENT.md          # Ops runbook
    ├── SECURITY_OVERVIEW.md   # Security posture & testing
    ├── POLICY_PACKS.md        # Ready-made Rego policies
    └── REFERENCE_INTEGRATION.md  # SDK integration guide
```

## 🔌 API Reference

### Check Action (Main Entry Point)

```bash
POST /api/v1/check
Authorization: Bearer <token>

{
  "identity_id": "550e8400-e29b-41d4-a716-446655440000",
  "action": {
    "action_type": "WITHDRAWAL",
    "amount": "50000",
    "asset": "USDC",
    "target_address": "0x742d35Cc6634C0532925a3b844Bc9e7595f..."
  },
  "context": {
    "ip_address": "192.168.1.1",
    "timestamp": "2024-12-25T12:00:00Z"
  }
}
```

**Response:**

```json
{
  "success": true,
  "data": {
    "decision_id": "a1b2c3d4-...",
    "decision": "REQUIRE_APPROVAL",
    "reasons": [
      "Amount exceeds tier limit ($10,000 for Tier 1)",
      "New destination address"
    ],
    "required_approvers": ["risk_officer"],
    "policy_id": "withdrawal-limits-v1",
    "policy_version": "1.0.0"
  }
}
```

## Sample Rego Policy

```rego
package guardrail

import future.keywords.if
import future.keywords.in
import future.keywords.contains

default deny := []
default require_approval := []

# Deny if no KYC
deny contains "KYC verification required" if {
    not has_kyc_credential
}

# Block AI agents from changing beneficiary addresses
deny contains "AI agents cannot change beneficiary addresses" if {
    input.identity.identity_type == "AGENT"
    input.action.action_type == "WITHDRAWAL"
    input.action.metadata.target_address_is_new == true
}

# Require approval for large amounts
require_approval contains "risk_officer" if {
    input.action.action_type == "WITHDRAWAL"
    to_number(input.action.amount) > 10000
}

# Require approval for AI-initiated large withdrawals
require_approval contains "risk_officer" if {
    input.identity.identity_type == "AGENT"
    input.action.action_type == "WITHDRAWAL"
    to_number(input.action.amount) > 5000
}

has_kyc_credential if {
    input.identity.credentials[_].type == "KYC_LEVEL"
}
```

## 🔗 SDK Usage

### TypeScript

```typescript
import GuardRailClient from '@guardrail/sdk';

const client = new GuardRailClient({
  baseUrl: 'https://api.guardrail.dev',
  apiKey: 'gr_your_api_key',
});

const decision = await client.checkWithdrawal({
  identityId: 'user-123',
  amount: '50000',
  asset: 'USDC',
  destinationAddress: '0x...',
});
```

### Python

```python
from guardrail_sdk import GuardRailClient

client = GuardRailClient(
    base_url="https://api.guardrail.dev",
    api_key="gr_your_api_key",
)

decision = client.check_withdrawal(
    identity_id="user-123",
    amount="50000",
    asset="USDC",
    destination_address="0x...",
)
```

## Reference Integration (AI trading bot + approvals)

- TypeScript example: `sdk/typescript/examples/ai-trading-bot.ts`
- Python example: `sdk/python/examples/ai_trading_bot.py`
- Flow: the bot calls `checkWithdrawal` before moving funds; on `REQUIRE_APPROVAL` it queues human sign-off; on `DENY` it halts; on `ALLOW` it executes.
- Configure `GUARDRAIL_BASE_URL` and `GUARDRAIL_API_KEY`, then run with `npx tsx sdk/typescript/examples/ai-trading-bot.ts` or `python sdk/python/examples/ai_trading_bot.py`.
- Surface `decision_id`, `required_approvers`, and `reasons` in your approval UI so reviewers see exactly why a decision was made.
- See `docs/REFERENCE_INTEGRATION.md` for end-to-end steps (bot -> GuardRail -> human approval -> execution).
- Quick smoke test: `node scripts/smoke_decision.mjs` (set `GUARDRAIL_BASE_URL`, `GUARDRAIL_API_KEY`, `IDENTITY_ID`, `DESTINATION`).

## Policy Packs (ready-made Rego)

- Pack files live in `backend/policy-engine/policy-packs/`
  - `withdrawal_tiers.rego`: KYC-tiered limits, new-address friction, 4/6-eyes escalation, kill switches
  - `sanctions_blocklist.rego`: sanctions deny/escalate + destination blocklists
  - `agent_guardrails.rego`: AI-specific caps, beneficiary-change blocks, strategy allow-list
- Import with: `curl -X POST $POLICY_ENGINE_URL/api/v1/policies -d '{"name":"withdrawal-tiers","description":"...","rego_source":"$(cat backend/policy-engine/policy-packs/withdrawal_tiers.rego)"}'` (see `docs/POLICY_PACKS.md` for full snippets).
- Policy engine default port: **3002** (or via API gateway).

## Performance Targets

| Metric | Target |
|--------|--------|
| Policy check latency | < 10ms p50, < 50ms p99 |
| Event write throughput | > 10,000/sec |
| API availability | 99.9% |

## Contributing

- See [CONTRIBUTING.md](CONTRIBUTING.md) for branch flow, required checks, and review expectations.
- Our community standards follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

This project is licensed under the [MIT License](LICENSE).

---

Built with intent for the crypto compliance community
