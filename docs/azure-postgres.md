# Azure Database for PostgreSQL Flexible Server rollout

Goal: move GuardRail data plane from local Postgres to managed Azure Postgres while keeping a fast rollback path to local dev.

## Provisioning (portal or az CLI)

1) Create **Flexible Server** (dev size, HA zone redundant, PostgreSQL 16).
2) Set **authentication**: password + optionally Azure AD (managed identity). Disable public access unless needed temporarily.
3) Networking: prefer **private endpoint** into the app VNet; otherwise restrict firewall to office/VPN IPs. Disable public when private is live.
4) Create DB `guardrail`. Enable extension `pgcrypto`.
5) Set **TLS required**. Keep minimum TLS version 1.2.
6) Backups: 7–14 day retention; enable geo-redundant if desired.

## Access & secrets

- Create app user: `guardrail_app` with strong password; grant minimal privileges to `guardrail` DB (`CONNECT`, `USAGE` schema, table CRUD, sequences).
- Store the connection string in **Azure Key Vault** (secret name `DATABASE_URL`), not in app settings.
- If using managed identity, store the server FQDN and configure `PGSSLMODE=require` + `sslmode=require` in clients.

## App configuration

- Update `.env` / deployment env:
  - `DATABASE_URL=postgres://guardrail_app:<secret>@<server>.postgres.database.azure.com:5432/guardrail?sslmode=require`
  - `CORS_ALLOWED_ORIGINS=https://console.guardrail.dev,https://api.guardrail.dev`
- For local dev keep `.env.local` pointing to localhost Postgres; switch via env only.
- Compose/orchestrator: allow overriding `DATABASE_URL` via env injection when targeting Azure.

## Migration steps

1) From workstation/VPN: run existing SQLx migrations against the Azure DB.

   ```bash
   cd backend && sqlx migrate run
   ```

2) Smoke test connectivity: `psql <DATABASE_URL> -c "select 1"`.
3) Point **one service** (api-gateway) to Azure using env override; run health + `/health/ready`.
4) Point remaining services after validation; monitor logs for slow queries.
5) Rollback plan: flip `DATABASE_URL` back to local Postgres; keep local instance up to date with periodic `pg_dump` until confident.

## Observability

- Enable server metrics in Azure Monitor; alert on CPU, connections, storage, slow query log.
- Consider pgBouncer for connection pooling if max connections approached.

## Checklist

- [ ] Server provisioned (HA, TLS required)
- [ ] Private endpoint/VNet set; public access disabled or IP-restricted
- [ ] Key Vault secret `DATABASE_URL` created
- [ ] App user `guardrail_app` least-privilege
- [ ] `pgcrypto` enabled
- [ ] Migrations applied; smoke test passed
- [ ] Rollback path documented (.env toggle)
- [ ] Monitoring/alerts configured
