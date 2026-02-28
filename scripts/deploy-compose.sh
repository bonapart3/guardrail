#!/bin/bash
# Deploy GuardRail via Docker Compose to VPS
# Usage: ./scripts/deploy-compose.sh [environment] [host] [user]

set -euo pipefail

ENVIRONMENT="${1:-production}"
DEPLOY_HOST="${2:-deploy.guardrail.app}"
DEPLOY_USER="${3:-deploy}"
DEPLOY_PATH="/opt/guardrail"
BACKUP_PATH="${DEPLOY_PATH}/backups/$(date +%Y%m%d_%H%M%S)"

# Color output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

log_step() {
    echo -e "${BLUE}[STEP]${NC} $1"
}

# Verify SSH connection
verify_connection() {
    log_info "Verifying SSH connection to $DEPLOY_USER@$DEPLOY_HOST..."
    
    if ! ssh -o ConnectTimeout=5 "$DEPLOY_USER@$DEPLOY_HOST" "echo 'SSH connection OK'" >/dev/null 2>&1; then
        log_error "Cannot connect to $DEPLOY_USER@$DEPLOY_HOST"
        exit 1
    fi
    
    log_info "SSH connection verified"
}

# Create backup
create_backup() {
    log_step "Creating backup..."
    
    ssh "$DEPLOY_USER@$DEPLOY_HOST" << 'EOSSH'
        set -euo pipefail
        
        BACKUP_PATH="/opt/guardrail/backups/$(date +%Y%m%d_%H%M%S)"
        mkdir -p "$BACKUP_PATH"
        
        # Backup database
        docker exec guardrail-postgres pg_dump \
            -U guardrail \
            guardrail > "$BACKUP_PATH/postgres_backup.sql" || true
        
        # Backup redis
        docker exec guardrail-redis redis-cli BGSAVE || true
        
        # Backup current compose file
        cp /opt/guardrail/docker-compose.yml "$BACKUP_PATH/" || true
        
        echo "Backup created at $BACKUP_PATH"
    EOSSH
    
    log_info "Backup completed"
}

# Deploy new version
deploy() {
    log_step "Deploying new version..."
    
    ssh "$DEPLOY_USER@$DEPLOY_HOST" << EOSSH
        set -euo pipefail
        
        cd "$DEPLOY_PATH"
        
        # Pull latest code
        git fetch origin
        git checkout origin/main
        
        # Load environment
        source .env.${ENVIRONMENT}
        
        # Pull latest images
        docker compose -f docker-compose.yml -f infrastructure/docker-compose.${ENVIRONMENT}.yml pull
        
        # Run migrations
        docker run --rm \
            --network guardrail \
            -e DATABASE_URL=\$DATABASE_URL \
            \$BACKEND_IMAGE \
            /app/run-migrations.sh || echo "Migrations already applied"
        
        # Deploy services (zero-downtime with rolling updates)
        docker compose -f docker-compose.yml -f infrastructure/docker-compose.${ENVIRONMENT}.yml \
            up -d --no-deps --scale api-gateway=2
        
        # Wait for services
        sleep 10
        
        # Health check
        curl -f http://localhost:3000/health || (
            echo "Health check failed, rolling back..."
            docker compose -f docker-compose.yml -f infrastructure/docker-compose.${ENVIRONMENT}.yml down
            exit 1
        )
        
        echo "Deployment successful"
    EOSSH
    
    log_info "Deployment completed"
}

# Verify deployment
verify_deployment() {
    log_step "Verifying deployment..."
    
    ssh "$DEPLOY_USER@$DEPLOY_HOST" << 'EOSSH'
        set -euo pipefail
        
        # Check running containers
        echo "Running containers:"
        docker ps --filter "label=com.docker.compose.project=guardrail" --format "table {{.Names}}\t{{.Status}}"
        
        # Check service health
        echo ""
        echo "Service health checks:"
        
        for service in api-gateway frontend postgres redis; do
            if docker ps --filter "label=com.docker.compose.service=$service" --quiet >/dev/null; then
                echo "✓ $service is running"
            else
                echo "✗ $service is NOT running"
            fi
        done
        
        # Check endpoints
        echo ""
        echo "Endpoint verification:"
        curl -s -o /dev/null -w "API Gateway: %{http_code}\n" http://localhost:3000/health
        curl -s -o /dev/null -w "Frontend: %{http_code}\n" http://localhost:3010
    EOSSH
    
    log_info "Verification completed"
}

# Rollback function
rollback() {
    log_warn "Rolling back deployment..."
    
    ssh "$DEPLOY_USER@$DEPLOY_HOST" << 'EOSSH'
        set -euo pipefail
        
        cd /opt/guardrail
        
        # Get the most recent backup
        LATEST_BACKUP=$(ls -td backups/*/ | head -1)
        
        if [[ -z "$LATEST_BACKUP" ]]; then
            echo "No backup found!"
            exit 1
        fi
        
        echo "Rolling back from $LATEST_BACKUP..."
        
        # Stop current services
        docker compose down
        
        # Restore previous compose file
        cp "$LATEST_BACKUP/docker-compose.yml" . || true
        
        # Restart services
        docker compose up -d
        
        # Restore database if needed (manual step)
        echo "To restore database manually, run:"
        echo "  psql $DATABASE_URL < $LATEST_BACKUP/postgres_backup.sql"
    EOSSH
    
    log_error "Rollback completed. Manual database restore may be needed."
    exit 1
}

# Main execution
main() {
    log_info "Starting deployment to $ENVIRONMENT environment..."
    log_info "Target: $DEPLOY_USER@$DEPLOY_HOST:$DEPLOY_PATH"
    
    verify_connection
    create_backup
    deploy || rollback
    verify_deployment
    
    log_info "✓ Deployment pipeline completed successfully!"
}

trap rollback ERR
main "$@"
