# GuardRail Justfile
# Run `just --list` or `just` to see available recipes

set shell := ["pwsh.exe", "-NoLogo", "-Command"]

# Display help
default:
    @just --list

# --- Frontend Tasks ---

# Start frontend development server
dev-frontend:
    cd frontend && npm run dev

# Run frontend linting
lint-frontend:
    cd frontend && npm run lint

# Build frontend
build-frontend:
    cd frontend && npm run build

# Run Playwright end-to-end tests
test-e2e:
    cd frontend && npx playwright test

# Run Storybook
storybook:
    cd frontend && npm run storybook

# --- Backend Tasks ---

# Check all backend code
check-backend:
    cargo check --workspace --all-targets

# Run backend tests
test-backend:
    cargo test --workspace

# Run clippy on backend
lint-backend:
    cargo clippy --workspace --all-targets -- -D warnings

# Build the Python orchestrator
build-orchestrator:
    python guardrail_orchestrator.py build

# --- All ---

# Build everything
build-all: build-frontend check-backend build-orchestrator
    echo "All built successfully"
