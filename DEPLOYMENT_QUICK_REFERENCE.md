# GuardRail Deployment Quick Reference

## Local Development

```bash
# Start everything
docker compose up -d

# View logs
docker compose logs -f backend
docker compose logs -f frontend

# Stop everything
docker compose down
```

## Staging Deployment (Automatic on `develop` push)

```bash
# Monitor
kubectl get pods -n guardrail-staging -w

# Logs
kubectl logs -n guardrail-staging deployment/api-gateway -f

# Rollback
kubectl rollout undo deployment/api-gateway -n guardrail-staging
```

## Production Deployment

### Via Git Push (Recommended)

```bash
git push origin main
# GitHub Actions handles everything
```

### Manual Kubernetes Deployment

```bash
# Setup
cp infrastructure/.env.production.example infrastructure/.env.production
# Edit .env.production with real values

# Deploy
./scripts/deploy-k8s.sh production guardrail-prod

# Monitor
kubectl get pods -n guardrail-prod -w
kubectl logs -n guardrail-prod deployment/api-gateway -f
```

### Manual Docker Compose Deployment

```bash
./scripts/deploy-compose.sh production deploy.guardrail.app deploy
```

## Pre-Deployment

```bash
# Run all checks
./scripts/pre-deploy-check.sh

# Must pass all checks before deploying
```

## Common Commands

### Kubernetes

```bash
# Check status
kubectl get all -n guardrail-prod

# View pod logs
kubectl logs -n guardrail-prod deployment/api-gateway --tail=50

# Execute command in pod
kubectl exec -it <pod-name> -n guardrail-prod -- /bin/bash

# Restart deployment
kubectl rollout restart deployment/api-gateway -n guardrail-prod

# Scale deployment
kubectl scale deployment api-gateway --replicas=5 -n guardrail-prod

# View resource usage
kubectl top pods -n guardrail-prod
kubectl top nodes
```

### Docker Compose

```bash
# Check status
docker compose ps

# View logs
docker compose logs backend
docker compose logs -f frontend

# Execute command
docker compose exec backend /bin/bash

# Stop/start
docker compose stop
docker compose start

# Recreate containers
docker compose up -d --force-recreate
```

### Database

```bash
# Connect to database
psql "$DATABASE_URL"

# Run migrations
psql "$DATABASE_URL" -f scripts/migrations/001_init.sql

# Check migration status
psql "$DATABASE_URL" -c "SELECT * FROM schema_migrations;"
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

## Troubleshooting

### Pod not starting

```bash
kubectl describe pod <pod-name> -n guardrail-prod
kubectl logs <pod-name> -n guardrail-prod
```

### Out of memory

```bash
kubectl top pods -n guardrail-prod --sort-by=memory
# Edit deployment.yaml and increase memory limit
kubectl apply -f infrastructure/k8s/production/deployment.yaml
```

### Database connection failed

```bash
# Verify environment variables
kubectl get secret guardrail-secrets -n guardrail-prod -o jsonpath='{.data.DATABASE_URL}' | base64 -d

# Test connection
psql "$(kubectl get secret guardrail-secrets -n guardrail-prod -o jsonpath='{.data.DATABASE_URL}' | base64 -d)" -c "SELECT 1;"
```

### Image pull failed

```bash
kubectl describe pod <pod-name> -n guardrail-prod | grep -i image
docker pull ghcr.io/guardrail/guardrail-backend:latest
```

## Rollback

```bash
# Kubernetes auto-rollback on health check failure
kubectl rollout undo deployment/api-gateway -n guardrail-prod

# Check rollback history
kubectl rollout history deployment/api-gateway -n guardrail-prod

# Rollback to specific revision
kubectl rollout undo deployment/api-gateway --to-revision=2 -n guardrail-prod
```

## Emergency Stops

```bash
# Scale to zero (stop all pods)
kubectl scale deployment api-gateway --replicas=0 -n guardrail-prod

# Or scale down
kubectl scale deployment api-gateway --replicas=1 -n guardrail-prod

# Stop all docker containers
docker compose down
```

## Environment Variables

| Variable | Purpose | Example |
|----------|---------|---------|
| `DATABASE_URL` | PostgreSQL connection | `postgresql://user:pass@host:5432/db` |
| `REDIS_URL` | Redis connection | `redis://host:6379` |
| `JWT_SECRET` | Token signing | 32+ char random string |
| `SERVICE_AUTH_SECRET` | Internal service auth | 32+ char random string |
| `SOLANA_RPC_URL` | Solana node | `https://api.mainnet-beta.solana.com` |
| `ETH_RPC_URL` | Ethereum/Base node | `https://mainnet.infura.io/v3/key` |
| `SENTRY_DSN` | Error tracking | `https://key@sentry.io/project` |

## Quick Links

- GitHub Actions: https://github.com/your-org/guardrail/actions
- Sentry: https://sentry.io/organizations/guardrail
- Production API: https://api.guardrail.app
- Staging API: https://api-staging.guardrail.app
- Documentation: ./DEPLOYMENT_PIPELINE.md

## Slack Notifications

Deployments automatically post to Slack with:
- Status (success/failure)
- Commit hash
- Branch
- Author
- Link to GitHub Actions workflow

Subscribe to: `#guardrail-deployments` channel

## Emergency Contact

- DevOps Lead: devops@guardrail.app
- On-Call: Check PagerDuty
- Critical Issues: Page on-call engineer
