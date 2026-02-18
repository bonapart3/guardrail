# Azure VM Setup (GuardRail API)

This runbook assumes:
- You already have an Azure VM (Ubuntu 22.04+)
- You already have Azure Postgres Flexible Server
- You will run `guardraild` on port `3005` behind Nginx

## 1) Prepare VM

```bash
sudo apt update
sudo apt install -y build-essential pkg-config libssl-dev ca-certificates curl git nginx postgresql-client
curl https://sh.rustup.rs -sSf | sh -s -- -y
source "$HOME/.cargo/env"
```

## 2) Deploy code to VM

```bash
cd /opt
sudo git clone https://github.com/bonapart3/guardrail.git guardrail
sudo chown -R $USER:$USER /opt/guardrail
cd /opt/guardrail
cp .env.example .env
```

## 3) Configure `.env`

Set at least:

```bash
DATABASE_URL=postgres://guardrail_app:<password>@<server>.postgres.database.azure.com:5432/guardrail?sslmode=require
REDIS_URL=redis://<redis-host>:6379
JWT_SECRET=<random-64+chars>
PORT=3005
BIND_ADDR=127.0.0.1
CORS_ORIGINS=https://api.guardrail.dev
```

Generate a strong JWT secret:

```bash
openssl rand -base64 48
```

## 4) Initialize database

```bash
pwsh ./scripts/bootstrap-db.ps1
```

If PowerShell is unavailable on VM, run with `psql`:

```bash
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f scripts/init.sql
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f scripts/seed.sql
```

## 5) Build GuardRail

```bash
cargo build --release -p guardraild
```

## 6) Create systemd service

```bash
sudo tee /etc/systemd/system/guardrail.service >/dev/null <<'EOF'
[Unit]
Description=GuardRail API
After=network.target

[Service]
Type=simple
WorkingDirectory=/opt/guardrail
EnvironmentFile=/opt/guardrail/.env
ExecStart=/opt/guardrail/target/release/guardraild
Restart=always
RestartSec=5
User=www-data
Group=www-data

[Install]
WantedBy=multi-user.target
EOF
```

```bash
sudo chown -R www-data:www-data /opt/guardrail
sudo systemctl daemon-reload
sudo systemctl enable guardrail
sudo systemctl restart guardrail
sudo systemctl status guardrail --no-pager
```

Health check on VM:

```bash
curl http://127.0.0.1:3005/api/v1/health
```

## 7) Configure Nginx

```bash
sudo tee /etc/nginx/sites-available/guardrail >/dev/null <<'EOF'
server {
    listen 80;
    server_name api.guardrail.dev;

    location / {
        proxy_pass http://127.0.0.1:3005;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
EOF
```

```bash
sudo ln -sf /etc/nginx/sites-available/guardrail /etc/nginx/sites-enabled/guardrail
sudo nginx -t
sudo systemctl reload nginx
```

## 8) TLS + DNS

- Point `api.guardrail.dev` DNS to VM public IP.
- Use certbot or Cloudflare TLS termination.

## 9) Quick verification checklist

```bash
sudo systemctl is-active guardrail
sudo systemctl is-active nginx
curl -f http://127.0.0.1:3005/api/v1/health
curl -f https://api.guardrail.dev/api/v1/health
```
