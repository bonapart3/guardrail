# External Security Audit Scope - GuardRail

## Project Overview

GuardRail is a compliance and governance middleware for real-world asset (RWA) movement. It consists of a Rust-based microservices backend and a Solana-based anchoring program.

## Audit Targets

### 1. Solana Anchor Program (`contracts/solana/programs/guardrail`)

- **Objective**: Ensure immutability and integrity of batch anchors.
- **Key Areas**:
  - **Access Control**: Authorization of anchors, authority-only operations.
  - **State Integrity**: Merkle root validation, event count bounds.
  - **State Compression**: Merkle tree integration and metadata storage.
  - **Reentrancy & Logic Errors**: PDA seed validation, account closing logic.

### 2. API Gateway (`backend/api-gateway`)

- **Objective**: Harden authentication and prevent unauthorized cross-service communication.
- **Key Areas**:
  - **JWT Hardening**: Token versioning, Redis-backed revocation.
  - **Session Management**: Refresh token invalidation upon revocation.
  - **Rate Limiting**: Stability against DoS.
  - **Service HMAC Signing**: Internal request authenticity.

### 3. Movement Ledger (`backend/movement-ledger`)

- **Objective**: Verify tamper-evidence of the hash chain.
- **Key Areas**:
  - **Hash Chain Logic**: Verification of SHA-256 links.
  - **Event Consistency**: Ensuring actor context is logged.

### 4. Policy Engine (`backend/policy-engine`)

- **Objective**: Secure Rego policy evaluation.
- **Key Areas**:
  - **Policy Isolation**: Safe execution of user-defined policies.
  - **Approval Workflow**: Integration with identities and signatures.

## Security Controls Implemented

- **JWT Revocation**: Token versioning (O(1) database check, cached in Redis).
- **Service-to-Service HMAC**: All internal requests are signed with a shared secret.
- **On-Chain Anchoring**: Batch roots are anchored to Solana for external proof.
- **Hardened Anchor Constraints**: Strict bounds on input data to prevent spam/overflow.

## Out of Scope

- Frontend UI components (unless related to sensitive data exposure).
- Infrastructure provider security (GCP/AWS).
- External identity provider vulnerabilities (unless related to our OIDC integration logic).
