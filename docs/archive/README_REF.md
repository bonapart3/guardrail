# GuardRail Refactoring Summary

This repository has been refactored to a single, high-performance Rust binary: `guardraild`.

## Removed Components

- Frontend (React/TS)
- Python Orchestrator (`guardrail_orchestrator.py`)
- API Gateway (microservice)
- Run Agent scripts

## New Architecture

- `backend/guardraild`: The consolidated monolithic binary.
- `backend/identity-service`: Refactored to a library crate.
- `backend/policy-engine`: Refactored to a library crate.
- `backend/movement-ledger`: Refactored to a library crate.
- `backend/chain-anchor`: Refactored to a library crate.

## How to Run

### Local Development

1. Ensure Postgres and Redis are running. You can use the provided Docker Compose for infrastructure only:
   ```bash
   docker-compose up -d db redis
   ```

2. Run the binary:
   ```bash
   # In the root directory or inside backend/
   cargo run -p guardraild
   ```

### Full Deployment via Docker
A simplified `docker-compose.yml` is provided in the root to run the full stack (infrastructure + application):
```bash
docker-compose up --build
```

The application will be available at `http://localhost:3000`.

## Configuration
The application uses environment variables defined in `.env` (or Docker environment). Key variables:

- `DATABASE_URL`: Postgres connection string.
- `REDIS_URL`: Redis connection string.
- `ANCHOR_BATCH_SIZE`: Events per batch (default 1000).
- `ANCHOR_INTERVAL_SECS`: Anchoring interval (default 60s).
- `ETHEREUM_ENABLED`: Set to `true` to enable Ethereum anchoring (requires RPC URL).
- `SOLANA_ENABLED`: Set to `true` to enable Solana anchoring (requires RPC URL).
