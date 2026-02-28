# GuardRail Deployment Pipeline

Complete, production-ready deployment system for GuardRail with support for Kubernetes, Docker Compose, and GitHub Actions CI/CD.

## 📋 What's Included

### GitHub Actions Workflows

| Workflow | Trigger | Purpose |
|----------|---------|---------|
| `ci.yml` | Every push/PR | Code quality, security, tests |
| `deploy-production.yml` | Push to `main` | Build, deploy to K8s, migrations, smoke tests |
| `deploy-staging.yml` | Push to `develop`/`staging` | Staging deployment + integration tests |
| `security.yml` | Every push | Vulnerability scanning, SAST |

### Deployment Targets

1. **Kubernetes (Recommended)** - High availability, auto-scaling, self-healing
2. **Docker Compose (VPS)** - Simpler, self-hosted, lower cost
3. **Local Development** - Full stack with Docker Compose

### Infrastructure Files

```
infrastructure/
├── k8s/
│   ├── production/
│   │   ├── namespace.yaml
│   │   ├── configmap.yaml
│   │   ├── secret.yaml
│   │   ├── deployment.yaml
│   │   ├── service.yaml
│   │   └── ingress.yaml
│   └── staging/
│       └── (same structure)
├── docker-compose.production.yml
├── .env.production.example
└── monitoring/
    ├── prometheus.yml
    ├── grafana-dashboards/
    └── alerting-rules.yml
```

### Scripts

```
scripts/
├── deploy-k8s.sh              # Deploy to Kubernetes
├── deploy-compose.sh          # Deploy via Docker Compose
├── pre-deploy-check.sh        # Pre-flight checks
└── health-check.sh            # Post-deployment verification
```

---

## 🚀 Quick Start

### 1. Local Development

```bash
git clone https://github.com/your-org/guardrail.git
cd guardrail

# Start all services
docker compose up -d

# Access
# Frontend: http://localhost:3010
# API: http://localhost:3000
```

### 2. Staging Deployment

Automatically triggered on push to `develop`:

```bash
# Monitor deployment
kubectl get pods -n guardrail-staging -w

# View logs
kubectl logs -n guardrail-staging -l app=api-gateway -f
```

### 3. Production Deployment

Push to `main` branch:

```bash
git commit -m "Feature: add new policy engine"
git push origin main

# GitHub Actions automatically:
# 1. Runs all tests and security checks
# 2. Builds Docker images
# 3. Deploys to Kubernetes
# 4. Runs database migrations
# 5. Executes smoke tests
# 6. Sends Slack notifications
```

---

## 🔧 Configuration

### GitHub Secrets

Set these in GitHub repository settings:

```
# Kubernetes
KUBE_CONFIG                   # Base64 encoded kubeconfig
STAGING_KUBE_CONFIG          # Staging cluster config

# Databases
PROD_DATABASE_URL            # postgresql://...
PROD_REDIS_URL              # redis://...

# Secrets
PROD_JWT_SECRET              # 32+ char random string
PROD_SERVICE_AUTH_SECRET     # 32+ char random string
PROD_SENTRY_DSN              # Sentry project URL

# APIs
PROD_API_URL                 # https://api.guardrail.app
PROD_FRONTEND_URL            # https://guardrail.app
PROD_API_TEST_TOKEN          # For smoke tests

# Blockchain
PROD_SOLANA_KEYPAIR          # Base64 encoded keypair
PROD_ETH_RPC_URL             # RPC endpoint URL

# Notifications
SLACK_WEBHOOK                # Slack webhook URL

# Deployment SSH (for compose)
DEPLOY_HOST                  # deploy.guardrail.app
DEPLOY_USER                  # deploy
DEPLOY_SSH_KEY               # Private SSH key
```

### Environment Files

Create environment-specific configs:

```bash
cp infrastructure/.env.production.example infrastructure/.env.production
nano infrastructure/.env.production

# Fill in:
# - DATABASE_URL
# - REDIS_URL
# - JWT_SECRET
# - SOLANA_RPC_URL
# - ETH_RPC_URL
# - etc.
```

---

## 📊 Deployment Workflows

### Production Workflow

```mermaid
graph LR
    A[Push to main] -->|Trigger| B[GitHub Actions]
    B --> C[Security Scan]
    C --> D{Pass?}
    D -->|No| E[Fail & Notify]
    D -->|Yes| F[Build Images]
    F --> G[Push to Registry]
    G --> H[Deploy to K8s]
    H --> I[Run Migrations]
    I --> J[Smoke Tests]
    J --> K{Pass?}
    K -->|No| L[Rollback]
    K -->|Yes| M[Notify Success]
```

### Staging Workflow

```mermaid
graph LR
    A[Push to develop] -->|Trigger| B[Build Images]
    B --> C[Deploy to Staging]
    C --> D[Integration Tests]
    D --> E{Pass?}
    E -->|No| F[Notify Failure]
    E -->|Yes| G[Notify Success]
```

---

## 🎯 Deployment Targets

### Kubernetes (Production)

**Pros:**
- Auto-scaling, self-healing
- Rolling updates with zero downtime
- Native health checks & readiness probes
- Declarative infrastructure

**Deploy:**

```bash
./scripts/deploy-k8s.sh production guardrail-prod
```

**Monitor:**

```bash
kubectl get pods -n guardrail-prod
kubectl logs -n guardrail-prod -l app=api-gateway
kubectl describe pod <pod-name> -n guardrail-prod
```

### Docker Compose (VPS)

**Pros:**
- Simple, single-command deployment
- Lower overhead
- Self-hosted cost control

**Deploy:**

```bash
./scripts/deploy-compose.sh production deploy.guardrail.app deploy
```

**Verify:**

```bash
ssh deploy@deploy.guardrail.app
docker compose ps
docker compose logs backend
```

---

## 🔐 Security

### Pre-deployment Checks

```bash
./scripts/pre-deploy-check.sh
```

Verifies:
- ✓ Code passes clippy/fmt
- ✓ No security vulnerabilities (cargo audit)
- ✓ All tests pass
- ✓ Docker build succeeds
- ✓ Migration scripts exist
- ✓ Environment variables configured

### GitHub Actions Security

- All secrets use GitHub encrypted secrets
- SSH keys for deployment are read-only
- Container registry uses personal access tokens (no passwords)
- SAST scanning on every push (Trivy, cargo-audit)

---

## 🔄 Rollback

### Automatic Rollback (K8s)

Kubernetes automatically rolls back if health checks fail:

```bash
kubectl rollout status deployment/api-gateway -n guardrail-prod
kubectl rollout history deployment/api-gateway -n guardrail-prod
kubectl rollout undo deployment/api-gateway -n guardrail-prod
```

### Manual Rollback

```bash
# Via Docker Compose
ssh deploy@vps
docker compose down
git checkout previous-tag
docker compose up -d

# Via Kubernetes
kubectl set image deployment/api-gateway \
  api-gateway=ghcr.io/guardrail/guardrail-backend:v0.1.0 \
  -n guardrail-prod
```

---

## 📈 Monitoring

### Health Checks

```bash
# API Gateway
curl https://api.guardrail.app/health

# Frontend
curl https://guardrail.app

# Database
psql "$DATABASE_URL" -c "SELECT 1;"
```

### Logs

```bash
# Kubernetes
kubectl logs deployment/api-gateway -n guardrail-prod
kubectl logs deployment/frontend -n guardrail-prod

# Docker Compose
docker compose logs backend
docker compose logs frontend

# Follow logs
kubectl logs -f deployment/api-gateway -n guardrail-prod
```

### Metrics

```bash
# Pod resource usage
kubectl top pods -n guardrail-prod

# Node resource usage
kubectl top nodes

# Prometheus metrics
curl http://api-gateway:9090/metrics
```

---

## 🛠️ Troubleshooting

### Deployment Stuck

```bash
# Check pod events
kubectl describe pod <pod-name> -n guardrail-prod

# View logs
kubectl logs <pod-name> -n guardrail-prod

# Force restart
kubectl rollout restart deployment/api-gateway -n guardrail-prod

# Check resource constraints
kubectl top nodes
```

### Database Migration Failed

```bash
# Check migration logs
kubectl logs deployment/api-gateway -n guardrail-prod | grep -i migration

# Manual rollback
psql "$DATABASE_URL" -c "SELECT rollback();" # If reversible

# Restore from backup
psql "$DATABASE_URL" < backups/pre-migration.sql
```

### Image Pull Errors

```bash
# Check image registry credentials
kubectl get secrets docker-registry-credentials -n guardrail-prod

# Verify image exists
docker pull ghcr.io/guardrail/guardrail-backend:latest

# Check pod events
kubectl describe pod <pod-name> -n guardrail-prod
```

---

## 📚 File Structure

```
guardrail/
├── .github/workflows/
│   ├── ci.yml
│   ├── deploy-production.yml
│   ├── deploy-staging.yml
│   └── security.yml
├── infrastructure/
│   ├── k8s/
│   │   ├── production/
│   │   │   ├── namespace.yaml
│   │   │   ├── configmap.yaml
│   │   │   ├── secret.yaml
│   │   │   ├── deployment.yaml
│   │   │   ├── service.yaml
│   │   │   └── ingress.yaml
│   │   └── staging/
│   ├── docker-compose.production.yml
│   ├── docker-compose.yml
│   └── .env.production.example
├── scripts/
│   ├── deploy-k8s.sh
│   ├── deploy-compose.sh
│   └── pre-deploy-check.sh
├── docker-compose.yml
├── DEPLOYMENT_PIPELINE.md
└── README.md
```

---

## 🚨 Important Reminders

### Before Production Deployment

1. ✓ Run pre-deployment checks: `./scripts/pre-deploy-check.sh`
2. ✓ Review all environment variables in `infrastructure/.env.production`
3. ✓ Verify database backups are available
4. ✓ Ensure SSH keys have proper permissions (600)
5. ✓ Test rollback procedure in staging first

### After Deployment

1. ✓ Monitor logs for errors: `kubectl logs -f`
2. ✓ Verify health endpoints respond
3. ✓ Check database connectivity
4. ✓ Test critical user flows
5. ✓ Confirm metrics are being collected

---

## 📞 Support

### Common Issues

| Issue | Solution |
|-------|----------|
| Pod stuck in ImagePullBackOff | Check image registry credentials and image tags |
| CrashLoopBackOff | Check logs: `kubectl logs <pod>` |
| Database connection error | Verify DATABASE_URL and network connectivity |
| Out of memory | Increase memory limits in deployment.yaml |

### Getting Help

1. Check logs: `kubectl logs -n guardrail-prod`
2. Review this guide's troubleshooting section
3. Check GitHub Actions logs
4. Open an issue on GitHub
5. Contact: devops@guardrail.app

---

## 📖 Related Documentation

- [Full Deployment Guide](./DEPLOYMENT_PIPELINE.md)
- [Security Hardening](./SECURITY_HARDENING.md)
- [Kubernetes Best Practices](https://kubernetes.io/docs/concepts/configuration/overview/)
- [Docker Compose Reference](https://docs.docker.com/compose/compose-file/)

---

**Last Updated:** 2024
**Version:** 1.0
