#!/bin/bash
# Pre-deployment checklist for GuardRail
# Run this before every production deployment

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

PASS=0
FAIL=0

check_pass() {
    echo -e "${GREEN}✓${NC} $1"
    ((PASS++))
}

check_fail() {
    echo -e "${RED}✗${NC} $1"
    ((FAIL++))
}

# 1. Code Quality Checks
echo "=== CODE QUALITY CHECKS ==="

if cargo clippy --workspace -- -D warnings >/dev/null 2>&1; then
    check_pass "Cargo clippy passed"
else
    check_fail "Cargo clippy failed"
fi

if cargo fmt --all -- --check >/dev/null 2>&1; then
    check_pass "Cargo fmt check passed"
else
    check_fail "Cargo fmt check failed"
fi

# 2. Security Checks
echo ""
echo "=== SECURITY CHECKS ==="

if cargo audit --deny warnings >/dev/null 2>&1; then
    check_pass "Cargo audit passed (no vulnerabilities)"
else
    check_fail "Cargo audit found vulnerabilities"
fi

if grep -r "TODO: SECURITY" backend/ >/dev/null 2>&1; then
    check_fail "Security TODOs found in code"
else
    check_pass "No security TODOs in codebase"
fi

# 3. Build Checks
echo ""
echo "=== BUILD CHECKS ==="

if cargo build --release --workspace >/dev/null 2>&1; then
    check_pass "Cargo release build successful"
else
    check_fail "Cargo release build failed"
fi

if docker build -t guardrail-backend:test backend/ >/dev/null 2>&1; then
    check_pass "Docker build successful"
else
    check_fail "Docker build failed"
fi

# 4. Database Checks
echo ""
echo "=== DATABASE CHECKS ==="

if [[ -f "scripts/init.sql" ]]; then
    check_pass "Migration script exists"
else
    check_fail "Migration script not found"
fi

# 5. Configuration Checks
echo ""
echo "=== CONFIGURATION CHECKS ==="

required_env_vars=(
    "JWT_SECRET"
    "SERVICE_AUTH_SECRET"
    "DATABASE_URL"
    "REDIS_URL"
    "SOLANA_RPC_URL"
    "ETH_RPC_URL"
)

for var in "${required_env_vars[@]}"; do
    if grep -q "^${var}=" infrastructure/.env.production; then
        check_pass "Environment variable $var configured"
    else
        check_fail "Environment variable $var not configured"
    fi
done

# 6. Documentation Checks
echo ""
echo "=== DOCUMENTATION CHECKS ==="

if [[ -f "DEPLOYMENT.md" ]]; then
    check_pass "Deployment documentation exists"
else
    check_fail "Deployment documentation missing"
fi

if [[ -f "SECURITY.md" ]]; then
    check_pass "Security documentation exists"
else
    check_fail "Security documentation missing"
fi

# 7. Test Coverage
echo ""
echo "=== TEST COVERAGE ==="

if cargo test --workspace --release >/dev/null 2>&1; then
    check_pass "All tests pass"
else
    check_fail "Some tests failed"
fi

# Summary
echo ""
echo "======================================="
echo "Pre-deployment Checklist Summary"
echo "======================================="
echo -e "Passed: ${GREEN}$PASS${NC}"
echo -e "Failed: ${RED}$FAIL${NC}"
echo ""

if [[ $FAIL -gt 0 ]]; then
    echo -e "${RED}Deployment BLOCKED due to $FAIL check(s) failing${NC}"
    exit 1
else
    echo -e "${GREEN}All checks passed! Safe to deploy.${NC}"
    exit 0
fi
