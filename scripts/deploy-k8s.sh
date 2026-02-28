#!/bin/bash
# Deploy GuardRail to Kubernetes
# Usage: ./scripts/deploy-k8s.sh [environment] [namespace]

set -euo pipefail

ENVIRONMENT="${1:-production}"
NAMESPACE="${2:-guardrail-${ENVIRONMENT}}"
REGISTRY="ghcr.io"
IMAGE_PREFIX="${REGISTRY}/guardrail"

# Color output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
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

# Verify prerequisites
check_requirements() {
    log_info "Checking requirements..."
    
    command -v kubectl >/dev/null 2>&1 || { log_error "kubectl not found"; exit 1; }
    command -v envsubst >/dev/null 2>&1 || { log_error "envsubst not found"; exit 1; }
    
    # Check kubeconfig
    kubectl cluster-info >/dev/null 2>&1 || { log_error "Cannot connect to Kubernetes cluster"; exit 1; }
    
    log_info "All requirements met"
}

# Load environment variables
load_env() {
    local env_file="infrastructure/.env.${ENVIRONMENT}"
    
    if [[ ! -f "$env_file" ]]; then
        log_error "Environment file not found: $env_file"
        exit 1
    fi
    
    log_info "Loading environment from $env_file"
    export $(grep -v '^#' "$env_file" | xargs)
}

# Apply manifests with variable substitution
deploy_manifests() {
    log_info "Deploying to namespace: $NAMESPACE"
    
    # Create namespace
    kubectl create namespace "$NAMESPACE" --dry-run=client -o yaml | kubectl apply -f -
    
    # Apply manifests in order
    for manifest in \
        infrastructure/k8s/${ENVIRONMENT}/namespace.yaml \
        infrastructure/k8s/${ENVIRONMENT}/configmap.yaml \
        infrastructure/k8s/${ENVIRONMENT}/secret.yaml \
        infrastructure/k8s/${ENVIRONMENT}/deployment.yaml \
        infrastructure/k8s/${ENVIRONMENT}/service.yaml \
        infrastructure/k8s/${ENVIRONMENT}/ingress.yaml; do
        
        if [[ ! -f "$manifest" ]]; then
            log_warn "Manifest not found: $manifest, skipping..."
            continue
        fi
        
        log_info "Applying $manifest"
        envsubst < "$manifest" | kubectl apply -f -
    done
}

# Wait for rollout
wait_rollout() {
    log_info "Waiting for rollout to complete..."
    
    local timeout=300
    local start=$(date +%s)
    
    while true; do
        local elapsed=$(($(date +%s) - start))
        
        if [[ $elapsed -gt $timeout ]]; then
            log_error "Rollout timeout exceeded"
            exit 1
        fi
        
        local api_status=$(kubectl rollout status deployment/api-gateway -n "$NAMESPACE" 2>&1 || echo "not-ready")
        local frontend_status=$(kubectl rollout status deployment/frontend -n "$NAMESPACE" 2>&1 || echo "not-ready")
        
        if [[ "$api_status" == *"successfully rolled out"* ]] && [[ "$frontend_status" == *"successfully rolled out"* ]]; then
            log_info "Rollout complete"
            break
        fi
        
        log_info "Still waiting... (${elapsed}s)"
        sleep 10
    done
}

# Verify deployment health
verify_health() {
    log_info "Verifying deployment health..."
    
    # Check pod status
    kubectl get pods -n "$NAMESPACE"
    
    # Check service endpoints
    kubectl get svc -n "$NAMESPACE"
    
    # Get API Gateway endpoint
    local api_endpoint=$(kubectl get svc api-gateway -n "$NAMESPACE" -o jsonpath='{.status.loadBalancer.ingress[0].ip}' 2>/dev/null || echo "pending")
    log_info "API Gateway endpoint: $api_endpoint"
    
    # Wait for health endpoint
    local retries=0
    local max_retries=10
    
    while [[ $retries -lt $max_retries ]]; do
        if kubectl exec -n "$NAMESPACE" $(kubectl get pod -n "$NAMESPACE" -l app=api-gateway -o jsonpath='{.items[0].metadata.name}') -- curl -f http://localhost:3000/health >/dev/null 2>&1; then
            log_info "Health check passed"
            return 0
        fi
        
        log_warn "Health check attempt $((retries + 1))/$max_retries..."
        ((retries++))
        sleep 10
    done
    
    log_error "Health check failed after $max_retries attempts"
    exit 1
}

# Rollback on failure
rollback() {
    log_warn "Rolling back deployment..."
    kubectl rollout undo deployment/api-gateway -n "$NAMESPACE"
    kubectl rollout undo deployment/frontend -n "$NAMESPACE"
}

# Main execution
main() {
    log_info "Starting deployment to $ENVIRONMENT environment..."
    
    check_requirements
    load_env
    deploy_manifests
    wait_rollout
    verify_health
    
    log_info "Deployment completed successfully!"
    log_info "To view logs: kubectl logs -n $NAMESPACE -l app=api-gateway"
}

trap rollback ERR
main "$@"
