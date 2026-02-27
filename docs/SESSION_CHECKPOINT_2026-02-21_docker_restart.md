# Session Checkpoint (Docker Restart)

Date: 2026-02-21

## Completed before restart

- Disk cleanup performed; free space was raised from ~8.77 GB to a higher working range during cleanup/build cycles.
- Production gate checks run:
  - Backend (`SQLX_OFFLINE=true`): `cargo fmt`, `cargo clippy`, `cargo test`, feature-matrix checks all passed.
  - Frontend: `npm run lint`, `npm run type-check`, `npm run build` passed after config/dependency fixes.
- Production route source extracted from:
  - `c:\Users\tyler\Desktop\guardrail_production_route.docx`
  - Saved extract: `docs/PRODUCTION_ROUTE_SOURCE_EXTRACT.txt`

## Current blocker

- Docker engine API from CLI still returns `500` on `docker info`/`docker system df`.
- Docker Desktop process restart attempts from shell did not yield healthy Linux engine in this session.

## Resume plan after PC reboot

Run in repo root `c:\Users\tyler\Desktop\guardrail`:

```powershell
docker info
docker compose -f infrastructure/docker-compose.yml up -d
docker compose -f infrastructure/docker-compose.yml ps
```

Then health checks:

```powershell
curl http://localhost:3000/health
curl http://localhost:3001/health
curl http://localhost:3002/health
curl http://localhost:3003/health
curl http://localhost:3004/health
curl http://localhost:3010
```

Smoke:

```powershell
node scripts/smoke_decision.mjs
```

Optional storage reclaim after validation:

```powershell
docker system prune -af
```
