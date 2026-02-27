# GuardRail “Build-For-Dummies” Deployment Guide

This is the fastest, repeatable path to stand up GuardRail for a pilot on your domains:

- API at `https://api.guardrail.dev`
- Console at `https://console.guardrail.dev`
- Optional vanity/on-chain pointer at `guardrail.sol` (no config change needed unless you publish proofs there).

Below are the steps, env values to fill, and the exact commands to run.

---

## 1) Prerequisites

- Postgres 15/16 reachable from the stack.
- Redis 6+.
- Node.js 20+ (for Next.js console).
- Rust toolchain 1.75+.
- OpenSSL installed (on Windows set `OPENSSL_DIR`, `OPENSSL_LIB_DIR`, `OPENSSL_INCLUDE_DIR`, `OPENSSL_NO_VENDOR=1`).
- Cloudflare DNS access for `guardrail.dev`.

## 2) Environment (.env)

Copy `.env.example` to `.env` at repo root and set:

Required (replace the placeholders):

- `DATABASE_URL=postgres://<user>:<pass>@<host>:5432/guardrail`
- `REDIS_URL=redis://<host>:6379`
- `JWT_SECRET=` 32+ random chars
- `NEXTAUTH_SECRET=` 32+ random chars
- `NEXT_PUBLIC_API_URL=https://api.guardrail.dev`
- `NEXTAUTH_URL=https://console.guardrail.dev`
- `IDENTITY_SERVICE_URL=http://identity:3001` (or `http://localhost:3001` if running everything on one box)
- `POLICY_ENGINE_URL=http://policy:3002`
- `MOVEMENT_LEDGER_URL=http://ledger:3003`
- `CHAIN_ANCHOR_URL=http://anchor:3004`

Optional but recommended for prod:

- `RATE_LIMIT_REQUESTS` / `RATE_LIMIT_WINDOW_SECS` (e.g., 200, 60)
- `MAX_BODY_BYTES` (e.g., 1048576)
- Blockchain testnets:
  - `ETHEREUM_RPC_URL`, `ETHEREUM_PRIVATE_KEY`, `ETHEREUM_CONTRACT_ADDRESS`
  - `ETHEREUM_TRUST_SCORE_CONTRACT_ADDRESS` (optional, enables `/api/v1/trust-scores`)
  - `SOLANA_RPC_URL`, `SOLANA_PROGRAM_ID`, and one of:
    - `SOLANA_KEYPAIR_PATH` (preferred), or
    - `SOLANA_PRIVATE_KEY` (base58 secret)
  - `SOLANA_COMPRESSION_TREE_PUBKEY` (optional, enables compressed Solana anchoring when `chain-anchor` is built with `--features compressed-nfts`)
  - `SOLANA_COMPRESSION_PROGRAM_ID` (optional override; defaults to SPL Account Compression program)
  - `SOLANA_NOOP_PROGRAM_ID` (optional override; defaults to SPL Noop program)
- Observability: `SENTRY_DSN`, `AXIOM_API_TOKEN`

### 2.1) Secrets manager plan (production)

For production, do not rely on plaintext `.env` files on hosts. Use one of:

- HashiCorp Vault (KV v2 + short-lived service tokens)
- AWS SSM Parameter Store + KMS
- Azure Key Vault (recommended if you stay on Azure)

Minimum policy:

- `JWT_SECRET`, DB credentials, chain private keys, and API keys live in a secrets manager only.
- Inject secrets at process start (systemd env file generated from manager, or sidecar/agent).
- Rotate high-risk secrets every 30 days (or immediately after incidents).
- Block startup if required secrets are missing in `APP_ENV=production`/`staging`.

## 3) Local “pilot” run (one box, no Docker)

From repo root:

```bash
# 1) DB schema
psql "$DATABASE_URL" -f scripts/init.sql

# 2) SQLx offline data (already generated but safe to refresh)
cargo sqlx prepare --workspace --all

# 3) Run services (separate terminals)
cargo run --bin api-gateway
cargo run --bin identity-service
cargo run --bin policy-engine
cargo run --bin movement-ledger
cargo run --bin chain-anchor

# 4) Frontend
cd frontend
npm install
npm run dev   # opens on http://localhost:3000 or set PORT
```

## 4) Docker Compose (recommended for staging)

Create a `docker-compose.override.yml` with your secrets (or env file), then:

```bash
docker compose -f infrastructure/docker-compose.yml up -d postgres redis
docker compose -f infrastructure/docker-compose.yml up -d api-gateway identity-service policy-engine movement-ledger chain-anchor
docker compose -f infrastructure/docker-compose.yml up -d frontend
```

Ensure service URLs in `.env` point to the compose service names (see Section 2).

## 5) Cloudflare DNS

Add the following records (orange-cloud off while testing):

- `api.guardrail.dev` → your API host/IP (A/AAAA or CNAME)
- `console.guardrail.dev` → your frontend host/IP (A/AAAA or CNAME)
Update `.env` to match:
- `NEXT_PUBLIC_API_URL=https://api.guardrail.dev`
- `NEXTAUTH_URL=https://console.guardrail.dev`
If you front with Cloudflare, keep origin restricted and add TLS (letsencrypt or Cloudflare cert).

## 6) CORS & allowed hosts

In `.env`:

- Set `CORS_ALLOWED_ORIGINS=https://console.guardrail.dev,https://api.guardrail.dev`.
- The gateway and policy engine already read this variable directly at startup.

## 7) Auth choices (no external middleware needed)

Current stack:

- API: JWT or API keys handled internally in `api-gateway`.
- Console: NextAuth with credentials/JWT. Clerk/Auth0 are optional; no setup required now.
Action: keep using built-in auth; rotate `JWT_SECRET` and `NEXTAUTH_SECRET` for prod.

## 8) Build commands (CI or manual)

```bash
# Rust
cargo fmt -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all

# Frontend
cd frontend
npm install
npm run lint
npm run type-check
npm run build
```

## 9) Production run (single host)

```bash
# prerequisites: systemd services or pm2; set env file
cargo build --release --workspace
# run binaries with the same DATABASE_URL/REDIS_URL/JWT_SECRET etc.

cd frontend
npm run build
npm run start -- --hostname 0.0.0.0 --port 3010
```

Reverse-proxy (nginx/Caddy) routes:

- `https://api.guardrail.dev/*` → api-gateway :3000
- `https://console.guardrail.dev/*` → Next.js :3010

## 10) Safety checklist before go-live

- Secrets are non-default and stored outside git.
- Rate limiting enabled (env values set).
- HTTPS terminates at Cloudflare or your proxy; HTTP blocked.
- DB backups enabled; Postgres user not `postgres` in prod.
- CORS locked to `console.guardrail.dev`.
- `LOG_FORMAT=json` and Sentry/Prometheus wired if possible.

## 11) Nice-to-haves (future)

- Move Redis/Postgres to managed services.
- Add CI steps: `cargo fmt`, `cargo clippy`, `cargo test`, `npm run lint`, `npm run type-check`, `npm run build`, `docker build`, `trivy image`.
- Upgrade Next to 16.x when you’re ready to clear the remaining audit advisory.

That’s it—fill `.env`, set the two DNS records in Cloudflare, run the build commands, and start the services.
