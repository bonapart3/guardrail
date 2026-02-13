# GuardRail Deployment Guide

This guide covers deploying GuardRail to:
1.  **Local Development** (Docker Compose)
2.  **Google Cloud Run** (Recommended for scale-to-zero and ease of use)
3.  **General Docker VPS** (AWS EC2, DigitalOcean, etc.)

## 1. Local Development (Docker Compose)
The easiest way to run the full stack (Frontend + 5 Backend Services + DB + Redis).

### Prerequisites
-   Docker Desktop installed
-   Git

### Steps
1.  **Clone & Configure**
    ```bash
    git clone https://github.com/your-org/guardrail.git
    cd guardrail
    cp .env.example .env
    ```

2.  **Start Services**
    ```bash
    ./scripts/start.sh --docker
    ```
    *   Frontend: `http://localhost:3010`
    *   API Gateway: `http://localhost:3000`

## 2. Google Cloud Run (Production Recommended)
Google Cloud Run is ideal because it handles the 5 microservices efficiently, auto-scaling them independently.

### Prerequisites
-   Google Cloud CLI (`gcloud`) installed
-   A GCP Project created

### Architecture on GCP
-   **Cloud SQL (PostgreSQL):** Shared database.
-   **Memorystore (Redis):** Shared cache.
-   **Cloud Run Services:**
    -   `guardrail-gateway` (Publicly accessible)
    -   `guardrail-identity` (Private internal)
    -   `guardrail-policy` (Private internal)
    -   `guardrail-ledger` (Private internal)
    -   `guardrail-anchor` (Private internal)

### Deployment Script
(Save this as `deploy-gcp.sh`)
```bash
#!/bin/bash
PROJECT_ID="your-project-id"
REGION="us-central1"
DB_INSTANCE="guardrail-db"

# 1. Build Containers
gcloud builds submit --tag gcr.io/$PROJECT_ID/gateway backend/api-gateway
gcloud builds submit --tag gcr.io/$PROJECT_ID/identity backend/identity-service
gcloud builds submit --tag gcr.io/$PROJECT_ID/policy backend/policy-engine
gcloud builds submit --tag gcr.io/$PROJECT_ID/ledger backend/movement-ledger
gcloud builds submit --tag gcr.io/$PROJECT_ID/anchor backend/chain-anchor

# 2. Deploy Internal Services (No public ingress)
gcloud run deploy identity \
  --image gcr.io/$PROJECT_ID/identity \
  --platform managed \
  --region $REGION \
  --no-allow-unauthenticated \
  --set-env-vars DATABASE_URL=...,REDIS_URL=...

# ... repeat for policy, ledger, anchor ...

# 3. Deploy Gateway (Public)
gcloud run deploy gateway \
  --image gcr.io/$PROJECT_ID/gateway \
  --platform managed \
  --region $REGION \
  --allow-unauthenticated \
  --set-env-vars IDENTITY_SERVICE_URL=https://identity-xyz.a.run.app,POLICY_ENGINE_URL=...
```

## 3. General Docker (VPS)
For AWS EC2 or DigitalOcean Droplets.

1.  **Provision Server:** Ubuntu 22.04 LTS recommended.
2.  **Install Docker:**
    ```bash
    curl -fsSL https://get.docker.com | sh
    ```
3.  **Deploy:**
    ```bash
    git clone ...
    cd guardrail
    # Update .env with production passwords!
    docker compose -f infrastructure/docker-compose.yml up -d --build
    ```
4.  **Security:**
    -   Put the frontend and API gateway behind a reverse proxy (Nginx/Caddy) with SSL (Let's Encrypt).
    -   Ensure ports 5432 (Postgres) and 6379 (Redis) are NOT exposed to the internet in `docker-compose.yml`.

## Environment Variables Reference
| Variable | Description | Default |
|----------|-------------|---------|
| `DATABASE_URL` | Postgres Connection String | `postgres://...` |
| `REDIS_URL` | Redis Connection String | `redis://...` |
| `JWT_SECRET` | Secret for signing tokens | **CHANGE_ME** |
| `ETHEREUM_RPC_URL` | L2 Node URL (Base/Arb) | - |
| `SOLANA_RPC_URL` | Solana Node URL | `https://api.devnet.solana.com` |
