# Copilot Instructions for GuardRail

## Project Overview

GuardRail is a microservices-based compliance and risk control layer for crypto and AI-driven money movements. It provides identity management, policy-based access control, and immutable audit trails with blockchain anchoring for exchanges, trading desks, RWA platforms, and prop shops.

**Tech Stack**: 
- **Backend**: Rust (Axum framework) - 5 microservices (api-gateway, identity-service, policy-engine, movement-ledger, chain-anchor)
- **Frontend**: Next.js 14 (App Router), TypeScript, Tailwind CSS, shadcn/ui components
- **Database**: PostgreSQL (with SQLx), Redis (caching/pub-sub)
- **Blockchain**: Ethereum L2 (Solidity via Foundry) + Solana (Anchor framework)
- **Policy Engine**: OPA/Rego (via regorus crate)
- **Testing**: Cargo test (Rust), Playwright (Frontend E2E), Foundry (Ethereum), Anchor (Solana)

**Architecture**: Microservices with API Gateway → Identity Service, Policy Engine, Movement Ledger, Chain Anchor. Each service has its own port (3000-3004) and handles specific domain logic. The Movement Ledger uses hash-chaining for tamper-evident logs. Chain Anchor periodically commits Merkle roots to Ethereum L2 and Solana for cryptographic proof.

## Development Setup

### Prerequisites
```bash
# Required tools and versions
Rust >= 1.75
Node.js >= 20.x
Docker & Docker Compose (for local infrastructure)
PostgreSQL >= 16.x (via Docker or local)
Redis >= 7.x (via Docker or local)

# Optional (for contract development)
Foundry (for Ethereum contracts)
Solana CLI + Anchor (for Solana programs)
```

### Quick Start
```bash
# Clone and setup
git clone https://github.com/bonapart3/guardrail.git
cd guardrail

# Copy environment template
cp .env.example .env

# Start everything (Docker-based)
./scripts/start.sh --docker

# OR start manually
docker-compose up -d postgres redis
./scripts/start.sh
```

### Build Commands

#### Backend (Rust)
```bash
cd backend

# Check compilation without building
cargo check --all

# Build all services (debug)
cargo build --all

# Build all services (release)
cargo build --release --all

# Build specific service
cargo build -p api-gateway
cargo build -p identity-service
cargo build -p policy-engine
cargo build -p movement-ledger
cargo build -p chain-anchor
```

#### Frontend (Next.js)
```bash
cd frontend

# Install dependencies
npm ci

# Build for production
npm run build

# Run development server with hot reload
npm run dev
```

### Testing Commands

#### Backend Tests
```bash
cd backend

# Run all tests
cargo test --all

# Run tests for specific service
cargo test -p policy-engine

# Run tests with output
cargo test -- --nocapture

# Run integration tests
cd ../scripts
python3 integration_test.py
```

#### Frontend Tests
```bash
cd frontend

# Run E2E tests (headless)
npm test

# Run E2E tests with UI
npm run test:ui

# Run E2E tests (headed mode)
npm run test:headed
```

#### Contract Tests
```bash
# Ethereum (Foundry)
cd contracts/ethereum
forge test -vvv

# Solana (Anchor)
cd contracts/solana
anchor test
```

### Code Quality Commands

#### Backend
```bash
cd backend

# Format code (MUST run before committing)
cargo fmt --all

# Check formatting
cargo fmt --all -- --check

# Lint with Clippy
cargo clippy --all-targets -- -D warnings

# Full CI check
cargo fmt --all -- --check && \
cargo clippy --all-targets -- -D warnings && \
cargo test --all
```

#### Frontend
```bash
cd frontend

# Format code (MUST run before committing)
# Note: Formatting handled by ESLint

# Lint code
npm run lint

# Type checking
npm run type-check

# Full CI check
npm run lint && npm run type-check && npm run build
```

## Code Standards

### General Principles
1. **Write self-documenting code** - Use clear, descriptive names for functions, variables, and types
2. **Follow DRY principles** - Extract common logic into shared utilities
3. **Keep functions small** - Single responsibility principle (aim for < 50 lines)
4. **Write tests first** - TDD approach for complex logic, especially policy evaluation
5. **Error handling** - Always use `Result` and `?` in Rust; never use `.unwrap()` or `.expect()` in production code

### Code Style

#### Rust Backend
- **Formatting**: Enforced by `rustfmt` - run `cargo fmt` before every commit
- **Naming conventions**:
  - Types/Structs: PascalCase (`Identity`, `PolicyEngine`)
  - Functions/variables: snake_case (`check_action`, `user_id`)
  - Constants: UPPER_SNAKE_CASE (`MAX_RETRIES`, `DEFAULT_TIMEOUT`)
  - Files: snake_case.rs (`policy_engine.rs`, `hash_chain.rs`)
- **Indentation**: 4 spaces (enforced by rustfmt)
- **Line length**: Maximum 100 characters
- **Imports**: Group by std, external crates, internal modules

```rust
// ✅ DO: Use Result and ? for error handling
pub async fn create_identity(data: CreateIdentityRequest) -> Result<Identity, ApiError> {
    validate_identity_data(&data)?;
    let identity = db::insert_identity(data).await?;
    Ok(identity)
}

// ❌ DON'T: Use unwrap() or expect() in production
pub fn get_user(id: Uuid) -> User {
    db::find_user(id).unwrap()  // Never do this!
}

// ✅ DO: Use explicit types and avoid 'any'-like patterns
pub fn calculate_risk_score(identity: &Identity, actions: &[Action]) -> RiskScore {
    // Implementation
}

// ✅ DO: Use structured logging with tracing
tracing::info!(identity_id = %identity.id, "Identity created successfully");
tracing::error!(error = %err, "Failed to connect to database");

// ❌ DON'T: Use println! or dbg! in production code
println!("User ID: {}", user.id);  // Use tracing::info! instead
```

#### TypeScript/JavaScript Frontend
- **Formatting**: Enforced by ESLint/Prettier
- **Naming conventions**:
  - Components: PascalCase (`IdentityList.tsx`, `PolicyBuilder.tsx`)
  - Functions/variables: camelCase (`checkAction`, `userId`)
  - Constants: UPPER_SNAKE_CASE (`API_BASE_URL`, `MAX_RETRY_COUNT`)
  - Files: kebab-case.ts or PascalCase.tsx for components
- **Indentation**: 2 spaces
- **Line length**: Maximum 100 characters
- **Quotes**: Single quotes for strings, double quotes for JSX attributes

```typescript
// ✅ DO: Use explicit types
interface CreateIdentityRequest {
  name: string;
  type: IdentityType;
  metadata?: Record<string, unknown>;
}

async function createIdentity(data: CreateIdentityRequest): Promise<Identity> {
  return apiClient.post('/identities', data);
}

// ❌ DON'T: Use 'any' type
function processData(data: any) {  // Avoid this
  // ...
}

// ✅ DO: Use optional chaining and nullish coalescing
const userName = identity?.profile?.name ?? 'Unknown';

// ❌ DON'T: Use nested ternaries
const status = isPending ? 'pending' : isApproved ? 'approved' : 'denied';  // Hard to read

// ✅ DO: Use early returns for clarity
function validateUser(user: User): ValidationResult {
  if (!user.email) {
    return { valid: false, error: 'Email required' };
  }
  if (!user.kyc_verified) {
    return { valid: false, error: 'KYC verification required' };
  }
  return { valid: true };
}
```

## Repository Structure

```
guardrail/
├── backend/
│   ├── shared/              # Shared types, errors, utilities (used by all services)
│   ├── api-gateway/         # Auth, routing, rate limiting (port 3000)
│   ├── identity-service/    # Identity CRUD, keys, credentials (port 3001)
│   ├── policy-engine/       # Rego policy evaluation (port 3002)
│   ├── movement-ledger/     # Event sourcing, hash chains (port 3003)
│   └── chain-anchor/        # Blockchain anchoring (port 3004)
├── frontend/
│   ├── app/                 # Next.js 14 app router pages
│   ├── components/          # Reusable UI components (shadcn/ui)
│   ├── lib/                 # API client, utilities
│   ├── types/               # TypeScript type definitions
│   └── stores/              # Zustand state management
├── contracts/
│   ├── ethereum/            # Solidity contracts (Foundry)
│   └── solana/              # Anchor programs
├── sdk/
│   ├── typescript/          # TypeScript/Node.js SDK
│   └── python/              # Python SDK
├── scripts/
│   ├── init.sql             # Database schema and seed data
│   ├── start.sh             # Start all services
│   ├── stop.sh              # Stop all services
│   ├── logs.sh              # View service logs
│   └── integration_test.py  # Integration tests
├── docs/
│   ├── ARCHITECTURE.md      # System architecture
│   ├── PLAN.md              # Requirements and design
│   ├── TODO.md              # Task tracking
│   └── PROGRESS.md          # Development log
└── infrastructure/
    └── docker-compose.yml   # Local development setup
```

## Testing Requirements

### Test Coverage
- **Minimum coverage**: 70% overall for backend
- **Critical paths**: 90%+ coverage for policy evaluation, hash chaining, and authentication
- **New features**: Must include tests before PR approval

### Unit Tests (Rust Backend)

```rust
// ✅ DO: Table-driven tests for multiple scenarios
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_risk_score_calculation() {
        let test_cases = vec![
            (100.0, "USDC", "WITHDRAWAL", 0.2),
            (50000.0, "USDC", "WITHDRAWAL", 0.8),
            (100.0, "BTC", "TRANSFER", 0.3),
        ];

        for (amount, asset, action_type, expected_score) in test_cases {
            let score = calculate_risk_score(amount, asset, action_type);
            assert!((score - expected_score).abs() < 0.01);
        }
    }

    #[tokio::test]
    async fn test_policy_evaluation_deny() {
        let engine = PolicyEngine::new().await;
        let decision = engine.evaluate_policy(
            "no-kyc-withdrawal",
            json!({
                "identity": {"kyc_verified": false},
                "action": {"type": "WITHDRAWAL", "amount": "10000"}
            })
        ).await.unwrap();
        
        assert_eq!(decision.decision, Decision::Deny);
        assert!(decision.reasons.contains(&"KYC verification required".to_string()));
    }
}
```

### Integration Tests
- Test complete workflows (create identity → bind credentials → check policy → verify event)
- Use test database (DATABASE_URL with `_test` suffix)
- Clean up test data after each test
- Test API endpoints with various payloads

```python
# scripts/integration_test.py
def test_withdrawal_approval_workflow():
    # Create identity
    identity = api.create_identity({"name": "Test User", "type": "HUMAN"})
    
    # Bind KYC credential
    api.bind_credential(identity.id, {"type": "KYC_LEVEL", "level": 1})
    
    # Check large withdrawal
    decision = api.check_action({
        "identity_id": identity.id,
        "action": {"type": "WITHDRAWAL", "amount": "50000", "asset": "USDC"}
    })
    
    assert decision["decision"] == "REQUIRE_APPROVAL"
    
    # Verify event recorded
    events = api.get_events(identity_id=identity.id)
    assert len(events) > 0
```

### E2E Tests (Frontend)
- Cover critical user journeys (create identity, create policy, review audit log)
- Use Page Object Model pattern
- Test accessibility with Playwright's accessibility checks
- Test responsive design (mobile, tablet, desktop)

## Documentation Requirements

### Code Documentation

#### Rust
```rust
/// Calculates the risk score for a given action based on identity credentials.
///
/// # Arguments
/// * `identity` - The identity performing the action
/// * `action` - Details of the action being evaluated
///
/// # Returns
/// A risk score between 0.0 (low risk) and 1.0 (high risk)
///
/// # Errors
/// Returns `PolicyError` if the policy evaluation fails
pub fn calculate_risk_score(
    identity: &Identity,
    action: &ActionDetails
) -> Result<f64, PolicyError> {
    // Implementation
}
```

#### TypeScript
```typescript
/**
 * Creates a new identity in the system.
 * 
 * @param data - Identity creation data including name, type, and metadata
 * @returns Promise resolving to the created identity
 * @throws {ApiError} If the API request fails or validation errors occur
 */
async function createIdentity(data: CreateIdentityRequest): Promise<Identity> {
  // Implementation
}
```

### README Updates
When making changes that affect:
- Installation/setup process → Update main README.md
- API endpoints or request/response formats → Update ARCHITECTURE.md
- Available commands or scripts → Update README.md
- Environment variables → Update .env.example and README.md
- Development workflow → Update CONTRIBUTE.md

### Changelog
For any user-facing changes or breaking changes, add an entry to the commit message following [Conventional Commits](https://www.conventionalcommits.org/) format.

## Security Guidelines

### Never Commit
- API keys, passwords, or secrets (use .env files, never commit them)
- Private keys or certificates
- Database credentials (use environment variables)
- JWT secrets or signing keys
- Blockchain private keys or mnemonics

### Security Practices
- **Input validation**: Always validate and sanitize user inputs using proper parsers (serde, zod)
- **SQL injection**: Use parameterized queries via SQLx (never string concatenation)
- **Error messages**: Don't expose sensitive information in error messages
- **Authentication**: JWT with proper expiry, API keys hashed with Argon2
- **Authorization**: Check permissions before every sensitive operation
- **Rate limiting**: Implement on API Gateway for all public endpoints
- **Dependencies**: Keep dependencies updated, run `cargo audit` regularly

```rust
// ✅ DO: Use parameterized queries with SQLx
sqlx::query_as!(
    Identity,
    "SELECT * FROM identities WHERE id = $1",
    identity_id
)
.fetch_one(&pool)
.await?

// ❌ DON'T: String concatenation for SQL
let query = format!("SELECT * FROM identities WHERE id = '{}'", identity_id);  // SQL injection!

// ✅ DO: Hash sensitive data before storage
let hashed_api_key = argon2::hash_password(&api_key)?;

// ✅ DO: Validate input before processing
#[derive(Deserialize, Validate)]
struct CreateIdentityRequest {
    #[validate(length(min = 1, max = 255))]
    name: String,
    #[validate(email)]
    email: Option<String>,
}
```

### Security Review Required For
- Authentication/authorization changes
- Policy evaluation logic changes
- Database schema changes
- API endpoint modifications that handle sensitive data
- Blockchain transaction signing
- File uploads or downloads
- Changes to error handling that might expose information

## Performance Guidelines

### Performance Targets
- **Policy evaluation latency**: < 10ms p50, < 50ms p99
- **API response time**: < 200ms for 95th percentile
- **Event write throughput**: > 10,000 events/second
- **Database queries**: < 100ms for standard queries
- **Frontend page load**: < 2s for First Contentful Paint
- **Frontend bundle size**: < 500KB (gzipped) for main bundle

### Performance Best Practices
- **Backend**:
  - Use connection pooling for database (SQLx Pool)
  - Cache frequently accessed data in Redis (policies, identity metadata)
  - Use pagination for large datasets (default: 50 items, max: 100)
  - Optimize database queries with indexes (see scripts/init.sql)
  - Use async/await properly, avoid blocking operations
  - Profile with `cargo flamegraph` for hot paths

- **Frontend**:
  - Use React Server Components where possible
  - Implement code splitting with Next.js dynamic imports
  - Lazy load heavy components (Monaco editor, charts)
  - Use TanStack Query for efficient data fetching and caching
  - Optimize images with Next.js Image component
  - Minimize bundle size with tree shaking

```rust
// ✅ DO: Use connection pooling
let pool = PgPoolOptions::new()
    .max_connections(20)
    .connect(&database_url)
    .await?;

// ✅ DO: Implement pagination
#[derive(Deserialize)]
struct PaginationParams {
    #[serde(default = "default_page")]
    page: i32,
    #[serde(default = "default_per_page")]
    per_page: i32,
}

fn default_page() -> i32 { 1 }
fn default_per_page() -> i32 { 50 }
```

## Git Workflow

### Commit Messages
Follow [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <description>

[optional body]

[optional footer]
```

**Types**: 
- `feat`: New feature
- `fix`: Bug fix
- `docs`: Documentation changes
- `style`: Code style changes (formatting, missing semicolons, etc.)
- `refactor`: Code refactoring without behavior changes
- `test`: Adding or updating tests
- `chore`: Maintenance tasks (dependencies, build config)
- `perf`: Performance improvements

**Examples**:
```
feat(policy): add support for time-based policy rules
fix(api-gateway): resolve JWT token expiry validation
docs(readme): update installation instructions for M1 Macs
refactor(ledger): extract hash chain logic into separate module
test(identity): add tests for credential binding
perf(policy): cache compiled Rego policies in Redis
```

### Branch Naming
- Feature: `feature/short-description` or `feat/short-description`
- Bug fix: `fix/short-description`
- Hotfix: `hotfix/short-description`
- Docs: `docs/short-description`

### Pull Request Requirements
- **Link to issue/ticket** if applicable
- **Include screenshots/videos** for UI changes
- **List manual testing performed** (what you tested and the results)
- **Update relevant documentation** (README, ARCHITECTURE, etc.)
- **Ensure all CI checks pass** (formatting, linting, tests, build)
- **Get approval** from at least one reviewer before merging
- **Keep PRs focused** - one feature or fix per PR

## Common Patterns

### Error Handling (Rust)

```rust
// ✅ DO: Define custom error types with thiserror
#[derive(Debug, thiserror::Error)]
pub enum PolicyError {
    #[error("Policy not found: {0}")]
    NotFound(String),
    
    #[error("Policy evaluation failed: {0}")]
    EvaluationError(String),
    
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
}

// ✅ DO: Use Result and ? for propagation
pub async fn evaluate_policy(
    policy_id: &str,
    input: Value
) -> Result<PolicyDecision, PolicyError> {
    let policy = fetch_policy(policy_id).await?;
    let result = execute_rego(&policy.rego_source, input)
        .map_err(|e| PolicyError::EvaluationError(e.to_string()))?;
    Ok(result)
}

// ✅ DO: Log errors before returning
pub async fn check_action(request: CheckActionRequest) -> Result<CheckActionResponse, ApiError> {
    let identity = get_identity(&request.identity_id).await.map_err(|e| {
        tracing::error!(error = %e, identity_id = %request.identity_id, "Failed to fetch identity");
        e
    })?;
    
    // Process...
}

// ❌ DON'T: Swallow errors silently
match do_something().await {
    Ok(result) => result,
    Err(_) => return Default::default(),  // Don't ignore errors!
}
```

### API Response Format (Rust)

```rust
// Standard success response
#[derive(Serialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<ResponseMeta>,
}

#[derive(Serialize)]
pub struct ResponseMeta {
    pub timestamp: DateTime<Utc>,
    pub request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pagination: Option<PaginationMeta>,
}

// Standard error response
#[derive(Serialize)]
pub struct ErrorResponse {
    pub success: bool,
    pub error: ErrorDetails,
    pub meta: ResponseMeta,
}

#[derive(Serialize)]
pub struct ErrorDetails {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Vec<ValidationError>>,
}
```

### State Management (Frontend)

```typescript
// ✅ DO: Use Zustand for client state
import { create } from 'zustand';

interface AppState {
  user: User | null;
  setUser: (user: User | null) => void;
  theme: 'light' | 'dark';
  toggleTheme: () => void;
}

export const useAppStore = create<AppState>((set) => ({
  user: null,
  setUser: (user) => set({ user }),
  theme: 'light',
  toggleTheme: () => set((state) => ({ 
    theme: state.theme === 'light' ? 'dark' : 'light' 
  })),
}));

// ✅ DO: Use TanStack Query for server state
import { useQuery, useMutation } from '@tanstack/react-query';

function useIdentities() {
  return useQuery({
    queryKey: ['identities'],
    queryFn: () => apiClient.getIdentities(),
    staleTime: 5 * 60 * 1000, // 5 minutes
  });
}

function useCreateIdentity() {
  const queryClient = useQueryClient();
  
  return useMutation({
    mutationFn: (data: CreateIdentityRequest) => 
      apiClient.createIdentity(data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['identities'] });
    },
  });
}
```

## Project-Specific Conventions

### Microservices Communication
- **API Gateway** is the only entry point from external clients
- Services communicate via HTTP on localhost (ports 3001-3004)
- Use `shared` crate for common types and errors to ensure consistency
- Each service has a `/health` endpoint for health checks

### Database Conventions
- Use SQLx for type-safe queries
- All tables have `created_at` and `updated_at` (automatically updated via triggers)
- Use UUIDs for primary keys (v4)
- Use proper foreign keys and indexes (see scripts/init.sql)
- For migrations, update scripts/init.sql (no separate migration files yet)

### Policy Engine Specifics
- Policies written in Rego (OPA language)
- Policies stored in database with versioning
- Use `regorus` crate for native Rust evaluation (no separate OPA process)
- Test policies with `/policies/:id/simulate` endpoint before activating
- Policy decisions: `ALLOW`, `DENY`, `REQUIRE_APPROVAL`

### Movement Ledger / Hash Chain
- Every event has a `previous_hash` linking to previous event
- Event hash includes: event data + previous hash
- Hash function: SHA-256
- Chain verification endpoint: `/events/verify-chain`
- Events are append-only (never update or delete)

### Blockchain Anchoring
- Batch events hourly into Merkle trees
- Store Merkle root on Ethereum L2 and Solana
- Provide proof generation endpoint: `/events/:id/proof`
- Retry failed anchor attempts with exponential backoff

## Deployment Considerations

### Environment Variables
All required environment variables should be documented in `.env.example`:

```bash
# Database
DATABASE_URL=postgresql://user:pass@localhost:5432/guardrail
REDIS_URL=redis://localhost:6379

# Blockchain
ETH_RPC_URL=https://eth-sepolia.g.alchemy.com/v2/YOUR-API-KEY
SOLANA_RPC_URL=https://api.devnet.solana.com

# Auth
JWT_SECRET=your-secret-key-here
API_KEY_SALT=your-salt-here

# Services (for development)
API_GATEWAY_PORT=3000
IDENTITY_SERVICE_PORT=3001
POLICY_ENGINE_PORT=3002
MOVEMENT_LEDGER_PORT=3003
CHAIN_ANCHOR_PORT=3004
```

### Database Migrations
- Currently using single init.sql file
- Always write reversible changes (document rollback in PR)
- Test migrations on development database before production
- Back up production database before running migrations

### Feature Flags
Not yet implemented, but plan to use for:
- Gradual rollout of ZK-SNARKs integration
- A/B testing policy evaluation algorithms
- Emergency kill switches for blockchain anchoring

## Task-Specific Guidelines for Copilot

### When Working on Bug Fixes
1. **Reproduce the bug** - Add a test that fails with the current code
2. **Fix the bug** - Make minimal changes to fix the issue
3. **Verify** - Ensure the new test passes
4. **Check for similar bugs** - Search codebase for similar patterns
5. **Update documentation** if the bug revealed incorrect documentation

### When Adding Features
1. **Check existing patterns** - Review similar features for consistency
2. **Update documentation first** - Add to PLAN.md or ARCHITECTURE.md if significant
3. **Write tests** - Unit tests for logic, integration tests for workflows
4. **Implement incrementally** - Build in small, testable pieces
5. **Consider performance** - Will this scale to 10,000 requests/sec?
6. **Update TODO.md** - Mark tasks as in-progress, then completed

### When Refactoring
1. **Ensure tests pass first** - Don't refactor broken code
2. **Make small changes** - Refactor in incremental steps
3. **Run tests after each change** - Catch regressions early
4. **Don't change behavior** - Only improve structure, not functionality
5. **Update comments** if code structure changes significantly
6. **Consider backward compatibility** - Especially for API changes

### When Adding API Endpoints
1. **Define in the right service** - Identity data → identity-service, etc.
2. **Add route in API Gateway** - Update routing in api-gateway/src/main.rs
3. **Add OpenAPI docs** - Use `#[utoipa::path]` macro
4. **Implement request/response types** in shared crate
5. **Add authentication** - Check JWT or API key as appropriate
6. **Add tests** - Unit test handler, integration test full endpoint
7. **Update SDK** - Add methods to TypeScript and Python SDKs

### When Working on Frontend
1. **Use existing components** - Check components/ for reusable pieces
2. **Follow shadcn/ui patterns** - Use Radix primitives for accessibility
3. **Use TanStack Query** - For all API calls
4. **Handle loading states** - Show spinners or skeletons
5. **Handle error states** - Show user-friendly error messages
6. **Test responsiveness** - Mobile, tablet, desktop viewports
7. **Run accessibility checks** - Use Playwright's accessibility testing

## Integration Points & Communication

### Inter-Service Communication
- API Gateway proxies requests to services on localhost:3001-3004
- Services share types via `backend/shared` crate
- No direct service-to-service calls (all through Gateway)

### External Services
- **PostgreSQL**: SQLx for type-safe queries, connection pooling
- **Redis**: Used for caching (policies, identity metadata) and pub/sub
- **Ethereum**: ethers-rs for L2 interactions, Solidity contracts via Foundry
- **Solana**: solana-sdk and anchor-client for program interactions

### Common Tasks

#### Add a New Endpoint
1. Define handler in appropriate service (e.g., `identity-service/src/handlers.rs`)
2. Add route in that service's router
3. Add proxy route in `api-gateway/src/main.rs`
4. Add OpenAPI docs with `#[utoipa::path]`
5. Update SDK clients (TypeScript and Python)

#### Test a Policy
1. Create or update policy via API: `POST /api/v1/policies`
2. Simulate with test data: `POST /api/v1/policies/:id/simulate`
3. Review decision and reasons in response
4. Iterate on Rego code until correct
5. Activate policy: `PUT /api/v1/policies/:id/activate`

#### Bootstrap ZK Integration (Future)
1. Add halo2 circuit in `backend/identity-service/src/zk_credential.rs`
2. Implement proof generation and verification
3. Add binding endpoint: `POST /api/v1/identities/:id/zk-bind`
4. Extend policy engine to evaluate ZK proofs in Rego
5. Update frontend to support ZK credential management

#### Add Rate Limiting (Future)
1. Add `governor` crate to api-gateway dependencies
2. Implement middleware in `api-gateway/src/middleware/rate_limit.rs`
3. Use Redis for distributed rate limit state
4. Configure limits per API key or user
5. Return 429 Too Many Requests with Retry-After header

## Questions or Clarifications?

If requirements are unclear or you need help:
1. **Check documentation first**: README.md, ARCHITECTURE.md, PLAN.md, TODO.md
2. **Review existing code**: Look for similar patterns in the codebase
3. **Check past PRs**: GitHub history might have examples
4. **Ask in comments**: Tag relevant team members in issue or PR
5. **Refer to Rust/Next.js docs**: For framework-specific questions

## Success Criteria

A good pull request from Copilot should:
- ✅ **Solve the stated problem completely** - All acceptance criteria met
- ✅ **Include comprehensive tests** - Unit, integration, and E2E where applicable
- ✅ **Follow all code style guidelines** - Formatting, naming, structure
- ✅ **Pass all automated checks** - CI/CD pipeline green
- ✅ **Update relevant documentation** - README, ARCHITECTURE, etc.
- ✅ **Have clear commit messages** - Following Conventional Commits
- ✅ **Handle errors gracefully** - No unwrap(), proper error types
- ✅ **Consider security** - Input validation, no secrets, proper auth
- ✅ **Consider performance** - Meets performance targets
- ✅ **Be ready to merge** - Minimal human review needed

## Reference Documentation

- **README.md**: Quick start guide and project overview
- **ARCHITECTURE.md**: System design and API specifications
- **PLAN.md**: Requirements, features, and technology decisions
- **TODO.md**: Current task backlog and status
- **PROGRESS.md**: Development session log
- **CONTRIBUTE.md**: Contribution guidelines
- **SECURITY.md**: Security policy and vulnerability reporting

For detailed implementation examples, always refer to existing code in the repository as the source of truth.
