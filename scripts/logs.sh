#!/bin/bash

# GuardRail Log Viewer

SERVICE=${1:-all}
COMPOSE_FILE="${COMPOSE_FILE:-infrastructure/docker-compose.yml}"

dc() {
    docker compose -f "$COMPOSE_FILE" "$@"
}

case "$SERVICE" in
    api|gateway)
        dc logs -f api-gateway
        ;;
    identity)
        dc logs -f identity-service
        ;;
    policy)
        dc logs -f policy-engine
        ;;
    ledger|movement)
        dc logs -f movement-ledger
        ;;
    anchor|chain)
        dc logs -f chain-anchor
        ;;
    frontend|console)
        dc logs -f frontend
        ;;
    postgres|db)
        dc logs -f postgres
        ;;
    redis)
        dc logs -f redis
        ;;
    all)
        dc logs -f
        ;;
    *)
        echo "Usage: $0 [service]"
        echo ""
        echo "Services:"
        echo "  api, gateway    - API Gateway"
        echo "  identity        - Identity Service"
        echo "  policy          - Policy Engine"
        echo "  ledger          - Movement Ledger"
        echo "  anchor          - Chain Anchor"
        echo "  frontend        - Console Frontend"
        echo "  postgres, db    - PostgreSQL"
        echo "  redis           - Redis"
        echo "  all             - All services (default)"
        exit 1
        ;;
esac
