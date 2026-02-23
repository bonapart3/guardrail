# Key & Secret Rotation Runbook

This runbook outlines the required steps for rotating cryptographic keys, database passwords, and service secrets in GuardRail.

## Scheduled Rotations

* **Internal Service Auth Secret (`SERVICE_AUTH_SECRET`)**: Every 90 days.
* **API Gateway JWT Secret (`JWT_SECRET`)**: Every 180 days.
* **Database Credentials**: Every 180 days.
* **Solana Anchor Auth Pair**: Annually, or upon personnel offboarding.

## Emergency Rotation (Compromise Scenario)

If an active secret is suspected to be leaked:

1. Immediately declare a Sev-1 incident.
2. Pause the on-chain GuardRail anchor program via `pause` instruction (blocks new commitments).
3. Execute the respective rotation steps below.
4. Unpause the program once all systems are verified healthy with new keys.

## Rotation Procedures

### 1. Internal Service Auth Secret (`SERVICE_AUTH_SECRET`)

*Note: This secret secures HMAC communications between microservices.*

1. Generate a new secure 64-byte random hex string.
2. Inject the new secret into the deployment secret manager (e.g., Azure Key Vault) alongside the old one (if supporting graceful fallback), or prepare for a hard rotation.
3. Since GuardRail services do not currently support multi-key verification concurrently for HMAC, this requires a brief coordinated restart.
4. Update the secret manager value for `SERVICE_AUTH_SECRET`.
5. Perform a rolling restart of all backend services (`policy-engine`, `identity-service`, `movement-ledger`, `chain-anchor`, `api-gateway`).
6. Monitor API Gateway logs for `auth_attempt` failures.

### 2. JWT Secret (`JWT_SECRET`)

*Note: Rotating this will invalidate all currently active user sessions.*

1. Generate a new high-entropy string: `openssl rand -base64 48`.
2. Update the `JWT_SECRET` in the secret manager.
3. Restart `api-gateway`.
4. Run the SQL query to revoke all existing refresh tokens:
   `UPDATE auth_refresh_tokens SET revoked_at = NOW() WHERE revoked_at IS NULL;`
5. Users will be prompted to log in again.

### 3. Database Credentials (PostgreSQL)

1. Provision a secondary password or create a new user `guardrail_app_v2` in the PostgreSQL database with identical grants.
2. Update the `DATABASE_URL` environment variable in the secret manager.
3. Perform a rolling restart of all backend services.
4. Once all services have reconnected, drop the old database user or revoke its password.

### 4. Solana Keypairs (`SOLANA_PRIVATE_KEY` / Keypair File)

1. Generate a new Solana keypair: `solana-keygen new -o new-anchor.json`.
2. Fund the new address with sufficient SOL for anchoring.
3. Using the `ProgramState` Upgrade Authority (or specifically the defined authority for `GuardRail Anchor`), submit an `authorize_anchor` transaction:
   `guardrail-cli authorize-anchor --new <NEW_PUBKEY> --signer <AUTHORITY_KEYPAIR>`
4. Update the environment variables in the deployment configuration of `chain-anchor` to use the new keypair.
5. Restart the `chain-anchor` service.
6. Verify successful anchor batches from the new address.
7. Submit a `revoke_anchor` transaction for the old key.
