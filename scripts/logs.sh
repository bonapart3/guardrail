#!/bin/bash

# GuardRail Log Viewer

SERVICE=${1:-all}

case "$SERVICE" in
    api|guardrail)
        docker compose logs -f guardrail
        ;;
    postgres|db)
        docker compose logs -f db
        ;;
    redis)
        docker compose logs -f redis
        ;;
    all)
        docker compose logs -f
        ;;
    *)
        echo "Usage: $0 [service]"
        echo ""
        echo "Services:"
        echo "  api, guardrail  - GuardRail service"
        echo "  postgres, db    - PostgreSQL"
        echo "  redis           - Redis"
        echo "  all             - All services (default)"
        exit 1
        ;;
esac
