# GuardRail Deployment Pipeline

Complete end-to-end deployment strategy for GuardRail across multiple environments.

## Overview

This deployment pipeline supports:
- **CI/CD via GitHub Actions**: Automated testing, building, and deployment
- **Kubernetes (K8s)**: Primary production deployment with high availability
- **Docker Compose**: VPS/self-hosted alternative deployment
- **Multi-environment**: Development, Staging, Production with separate configurations

---

## Quick Start

### 1. Local Development (Docker Compose)

```bash
# Clone and setup
git clone https://github.com/your-org/guardrail.git
cd guardrail
cp .env.example .env

# Start all services
docker compose up -d

# View logs
docker compose logs -f backend
```

**Access:**
- Frontend: http://localhost:3010
- API Gateway: http://localhost:3000
- PostgreSQL: localhost:5432
- Redis: localhost:6379

---

## 2. Kubernetes Deployment (Recommended for Production)

### Prerequisites

```bash
# Install kubectl
curl -LO "https://dl.k8s.io/release/$(curl -L -s https://dl.k8s.io/release/stable.txt)/bin/linux/amd64/kubectl"
chmod +x kubectl
sudo mv kubectl /usr/local/bin/

# Install helm (optional, for package management)
curl https://raw.githubusercontent.com/helm/helm/main/scripts/get-helm-3 | bash

# Setup kubeconfig
export KUBECONFIG=~/.kube/config
```

### Deploy to Kubernetes

```bash
# 1. Create environment file
cp infrastructure/.env.production.example infrastructure/.env.production
# Edit with actual values
nano infrastructure/.env.production

# 2. Run deployment script
./scripts/deploy-k8s.sh production guardrail-prod

# 3. Monitor deployment
kubectl get pods -n guardrail-prod -w
kubectl logs -n guardrail-prod -l app=api-gateway

# 4. Verify endpoints
kubectl get svc -n guardrail-prod
kubectl get ingress -n guardrail-prod
```

### Kubernetes Architecture

```
┌─────────────────────────────────────────────────────┐
│                    Kubernetes Cluster               │
├─────────────────────────────────────────────────────┤
│  ┌──────────────────────────────────────────────┐   │
│  │          INGRESS (Nginx + Let's Encrypt)     │   │
│  │  guardrail.app → Frontend                    │   │
│  │  api.guardrail.app → API Gateway             │   │
│  └──────────────────────────────────────────────┘   │
│           ↓                          ↓               │
│  ┌──────────────────┐      ┌──────────────────┐     │
│  │   Frontend (2x)  │      │ API Gateway (3x) │     │
│  │  Next.js Pods    │      │   Rust + Axum    │     │
│  └──────────────────┘      └──────────────────┘     │
│           ↓                          ↓               │
│  ┌──────────────────────────────────────────────┐   │
│  │        Identity Service (2x)                 │   │
│  │        Policy Engine (2x)                    │   │
│  │        Movement Ledger (2x)                  │   │
│  │        Chain Anchor (2x)                     │   │
│  └──────────────────────────────────────────────┘   │
│           ↓                                          │
│  ┌────────────────────────────────────────────────┐ │
│  │  Cloud SQL (PostgreSQL) + Memorystore (Redis) │ │
│  │  (Managed services or deployed StatefulSets)  │ │
│  └────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────┘
```

---

## 3. VPS Deployment (Docker Compose)

### Prerequisites

```bash
# Ubuntu 22.04 LTS recommended
sudo apt-get update
sudo apt-get install -y docker.io docker-compose git

# Add user to docker group
sudo usermod -aG docker $USER
newgrp docker

# Create deploy directory
sudo mkdir -p /opt/guardrail
sudo chown $USER:$USER /opt/guardrail
```

### Deploy via SSH

```bash
# 1. Setup deployment user and keys
ssh-keygen -t ed25519 -f ~/.ssh/guardrail_deploy

# Add to server's authorized_keys
# 2. Create environment file
./scripts/deploy-compose.sh production deploy.guardrail.app deploy

# View logs
ssh deploy@deploy.guardrail.app "docker compose -f /opt/guardrail/docker-compose.yml logs -f backend"
```

### VPS Architecture

```
┌──────────────────────────────────────┐
│         Ubuntu VPS / EC2 Instance    │
├──────────────────────────────────────┤
│  ┌────────────────────────────────┐  │
│  │  Nginx Reverse Proxy + TLS     │  │
│  │  (port 443 → 3000/3010)        │  │
│  └────────────────────────────────┘  │
│               ↓                       │
│  ┌────────────────────────────────┐  │
│  │    Docker Compose              │  │
│  │  ├─ api-gateway (port 3000)    │  │
│  │  ├─ frontend (port 3010)       │  │
│  │  ├─ postgres (port 5432)       │  │
│  │  ├─ redis (port 6379)          │  │
│  │  └─ opa (port 8181)            │  │
│  └────────────────────────────────┘  │
└──────────────────────────────────────┘
```

---

## GitHub Actions CI/CD Pipeline

### Workflow Files

1. **`.github/workflows/ci.yml`** - Runs on every PR and push
   - Rust linting, testing, security checks
   - Frontend TypeScript checks
   - Smart contract tests
   - SDK builds

2. **`.github/workflows/deploy-production.yml`** - Runs on main branch push
   - Build & push Docker images
   - Deploy to Kubernetes
   - Run database migrations
   - Smoke tests & health checks
   - Slack notifications

### Trigger Deployments Manually

```bash
# Via GitHub CLI
gh workflow run deploy-production.yml -f environment=production

# Via API
curl -X POST \
  -H "Accept: application/vnd.github.v3+json" \
  -H "Authorization: token $GITHUB_TOKEN" \
  https://api.github.com/repos/your-org/guardrail/actions/workflows/deploy-production.yml/dispatches \
  -d '{"ref":"main"}'
```

---

## Pre-Deployment Checklist

Before every production deployment:

```bash
./scripts/pre-deploy-check.sh
```

Checks:
- ✓ Code quality (clippy, fmt)
- ✓ Security vulnerabilities (cargo audit)
- ✓ All tests pass
- ✓ Docker builds successfully
- ✓ Migration scripts exist
- ✓ Environment variables configured

---

## Database Migrations

### Running Migrations

```bash
# Automatic (via deployment pipeline)
# Already handled in GitHub Actions workflow

# Manual migration (for emergency fixes)
psql "$DATABASE_URL" < scripts/migrations/001_initial_schema.sql

# Check migration status
psql "$DATABASE_URL" -c "SELECT * FROM schema_migrations ORDER BY version DESC LIMIT 5;"
```

### Creating New Migrations

```bash
# Create new migration file
cat > scripts/migrations/$(date +%s)_description.sql << EOF
-- Up
CREATE TABLE new_table (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Down
DROP TABLE new_table;
EOF
```

---

## Secrets Management

### Environment Variables

All sensitive values are stored as GitHub Secrets:

```
PROD_DATABASE_URL
PROD_REDIS_URL
PROD_JWT_SECRET
PROD_SERVICE_AUTH_SECRET
PROD_SOLANA_KEYPAIR
PROD_ETH_RPC_URL
PROD_SENTRY_DSN
SLACK_WEBHOOK
KUBE_CONFIG
DEPLOY_SSH_KEY
VERCEL_TOKEN
```

### Accessing Secrets

```bash
# In GitHub Actions (automatic)
- name: Deploy
  env:
    JWT_SECRET: ${{ secrets.PROD_JWT_SECRET }}

# Locally (from 1Password, LastPass, etc.)
export DATABASE_URL="$(op read op://vault/guardrail/database-url)"
```

---

## Rollback Procedures

### Automatic Rollback (K8s)

```bash
# Kubernetes automatically rolls back on health check failure
kubectl rollout undo deployment/api-gateway -n guardrail-prod
```

### Manual Rollback

```bash
# 1. Via Docker Compose
ssh deploy@vps "docker compose pull && docker compose up -d"

# 2. Via kubectl
kubectl set image deployment/api-gateway \
  api-gateway=ghcr.io/guardrail/guardrail-backend:previous-tag \
  -n guardrail-prod

# 3. Revert database changes
psql "$DATABASE_URL" < backups/pre-migration.sql
```

---

## Monitoring & Logs

### View Logs

```bash
# Kubernetes
kubectl logs -n guardrail-prod deployment/api-gateway --tail=100 -f

# Docker Compose
docker compose logs -f backend

# Sentry (Error tracking)
# Dashboard: https://sentry.io/organizations/guardrail
```

### Health Checks

```bash
# API Gateway
curl https://api.guardrail.app/health

# Frontend
curl https://guardrail.app

# Database
psql "$DATABASE_URL" -c "SELECT 1;"

# Redis
redis-cli -u "$REDIS_URL" PING
```

---

## Performance Optimization

### Database

```sql
-- Create indexes for common queries
CREATE INDEX idx_policies_org_id ON policies(organization_id);
CREATE INDEX idx_ledger_user_id ON movement_ledger(user_id);

-- Monitor slow queries
SELECT query, mean_exec_time, calls 
FROM pg_stat_statements 
ORDER BY mean_exec_time DESC 
LIMIT 10;
```

### Application

```yaml
# Increase replicas during peak hours
kubectl scale deployment api-gateway --replicas=5 -n guardrail-prod

# Adjust resource limits if needed
kubectl set resources deployment api-gateway \
  --limits=cpu=2,memory=2Gi \
  --requests=cpu=1,memory=1Gi \
  -n guardrail-prod
```

---

## Disaster Recovery

### Backup Strategy

- **Database**: Daily automated backups to S3 (retention: 30 days)
- **Persistent Volumes**: Snapshots every 6 hours
- **Configuration**: Version controlled in Git

### Recovery Time Objective (RTO)

- **API Gateway failure**: < 2 minutes (auto-failover)
- **Database failure**: < 15 minutes (restore from backup)
- **Complete infrastructure**: < 1 hour (redeploy from templates)

### Restore from Backup

```bash
# Restore database from backup
aws s3 cp s3://guardrail-backups/postgres_$(date -d '1 day ago' +%Y%m%d).sql.gz - | gunzip | psql "$DATABASE_URL"

# Restore Kubernetes volumes
kubectl cp guardrail-backup:/backups/postgres_backup.sql . 
psql "$DATABASE_URL" < postgres_backup.sql
```

---

## Troubleshooting

### Deployment Stuck

```bash
# Check pod events
kubectl describe pod <pod-name> -n guardrail-prod

# Check resource constraints
kubectl top nodes
kubectl top pods -n guardrail-prod

# Force restart
kubectl rollout restart deployment/api-gateway -n guardrail-prod
```

### High Memory Usage

```bash
# Identify memory-heavy pods
kubectl top pods -n guardrail-prod --sort-by=memory

# Adjust limits in deployment.yaml
resources:
  limits:
    memory: "2Gi"
  requests:
    memory: "1Gi"

# Apply changes
kubectl apply -f infrastructure/k8s/production/deployment.yaml
```

### Database Connection Errors

```bash
# Test connection
psql "$DATABASE_URL" -c "SELECT 1;"

# Check pod logs
kubectl logs -n guardrail-prod deployment/api-gateway | grep -i "database\|connection"

# Verify environment variables
kubectl get secrets guardrail-secrets -n guardrail-prod -o json | jq '.data.DATABASE_URL' | base64 -d
```

---

## Cost Optimization

### Kubernetes (GCP/AWS)

```bash
# Use Spot/Preemptible instances for non-critical services
# Scale down during off-peak hours

# Monitor costs
kubectl describe node | grep -E "cpu|memory"
```

### Docker Compose VPS

```bash
# Use smallest suitable instance size
# Monitor bandwidth usage
docker system df

# Clean up unused images/volumes
docker system prune -a
```

---

## Related Documentation

- [Security Hardening](./SECURITY_HARDENING.md)
- [Threat Model](./guardrail-threat-model.md)
- [API Documentation](./docs/API.md)
- [Contributing Guide](./CONTRIBUTING.md)

---

## Support

For deployment issues:
1. Check logs: `kubectl logs` or `docker compose logs`
2. Review this guide's Troubleshooting section
3. Open an issue: https://github.com/your-org/guardrail/issues
4. Contact: devops@guardrail.app
