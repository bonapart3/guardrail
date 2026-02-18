# Azure Postgres Bootstrap (GuardRail)

This is the minimal path to initialize GuardRail against Azure Database for PostgreSQL Flexible Server.

## 1) Set DATABASE_URL

Use your Azure server/user/db with TLS required:

```bash
DATABASE_URL=postgres://guardrail_app:<password>@<server>.postgres.database.azure.com:5432/guardrail?sslmode=require
```

## 2) Allow your client IP (temporary)

If you are not using private networking yet:

```bash
az postgres flexible-server firewall-rule create \
  --resource-group <rg> \
  --name <server> \
  --rule-name allow-my-ip \
  --start-ip-address <your_public_ip> \
  --end-ip-address <your_public_ip>
```

## 3) Initialize schema and seed

From repo root:

```powershell
$env:DATABASE_URL="postgres://guardrail_app:<password>@<server>.postgres.database.azure.com:5432/guardrail?sslmode=require"
pwsh ./scripts/bootstrap-db.ps1
```

If you only want schema (no demo admin/org seed):

```powershell
pwsh ./scripts/bootstrap-db.ps1 -SkipSeed
```

## 4) Verify connectivity

```bash
psql "$DATABASE_URL" -c "select now(), current_database();"
```

## 5) Run GuardRail against Azure DB

```bash
cargo run -p guardraild
```

Health check:

```bash
curl http://127.0.0.1:3005/api/v1/health
```
