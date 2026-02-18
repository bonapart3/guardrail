#!/bin/bash
set -e

echo "Stopping GuardRail services..."

# Stop Docker services
docker compose down

# Kill any local processes
pkill -f "guardraild" 2>/dev/null || true

echo "✓ All services stopped"
