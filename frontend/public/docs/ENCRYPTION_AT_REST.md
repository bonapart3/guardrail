# Encryption at Rest — Implementation Guide

**Document ID:** EAR-001  
**Version:** 1.0  
**Effective Date:** 2026-02-25  
**Owner:** Engineering Lead  
**Classification:** Internal  
**SOC 2 Controls:** CC6.1 (Encryption), C1.1 (Confidentiality)

---

## 1. Overview

This document describes the encryption-at-rest configuration for all GuardRail data stores. SOC 2 requires that Confidential and Restricted data (as classified in `DATA_CLASSIFICATION_POLICY.md`) is encrypted at rest to protect against unauthorized access to physical or virtual storage media.

## 2. Current State

| Data Store | Contains | Classification | Encrypted at Rest? | Action Required |
|---|---|---|---|---|
| PostgreSQL | Identity records, policy decisions, movement events, anchor batches, user credentials | Confidential + Restricted | ❌ No | **Yes — Critical** |
| Redis | Rate limit counters, session cache, token versions | Internal + Confidential | ❌ No | **Yes — High** |
| Docker Volumes | PostgreSQL data, Redis data | Confidential | ❌ No | **Yes — Critical** |
| On-chain (Solana/Ethereum) | Anchor Merkle roots, batch metadata | Public | ✅ N/A (public by design) | None |
| Git Repository | Source code, configs, policies | Internal | ✅ (GitHub encryption) | None |
| CI Artifacts | SBOM, geiger reports, build artifacts | Internal/Public | ✅ (GitHub encryption) | None |

## 3. Implementation Strategy

### 3.1 Cloud-Managed Database (Recommended for Production)

All major cloud providers offer transparent encryption at rest for managed databases. This is the **recommended approach** for production.

#### Azure Database for PostgreSQL

```bash
# Encryption at rest is enabled BY DEFAULT with Microsoft-managed keys.
# For customer-managed keys (CMK):
az postgres flexible-server create \
  --name guardrail-db \
  --resource-group guardrail-rg \
  --data-encryption-type CustomerManagedKey \
  --key-id https://your-vault.vault.azure.net/keys/postgres-key/version \
  --backup-identity your-identity \
  --backup-key-id https://your-vault.vault.azure.net/keys/backup-key/version
```

**Verification:**

```bash
az postgres flexible-server show \
  --name guardrail-db \
  --resource-group guardrail-rg \
  --query "dataEncryption"
```

#### AWS RDS for PostgreSQL

```bash
# Create with encryption enabled:
aws rds create-db-instance \
  --db-instance-identifier guardrail-db \
  --engine postgres \
  --engine-version 16 \
  --storage-encrypted \
  --kms-key-id alias/guardrail-db-key \
  --db-instance-class db.t3.medium
```

**Verification:**

```bash
aws rds describe-db-instances \
  --db-instance-identifier guardrail-db \
  --query "DBInstances[0].StorageEncrypted"
# Expected: true
```

#### GCP Cloud SQL for PostgreSQL

```bash
# Encryption at rest is ALWAYS ON with Google-managed keys.
# For CMEK:
gcloud sql instances create guardrail-db \
  --database-version=POSTGRES_16 \
  --disk-encryption-key=projects/PROJECT/locations/REGION/keyRings/RING/cryptoKeys/KEY
```

### 3.2 Self-Hosted Database (Docker/VM)

For self-hosted deployments, implement volume-level encryption:

#### Option A: LUKS Encrypted Volume (Linux)

```bash
# 1. Create an encrypted partition for PostgreSQL data
sudo cryptsetup luksFormat /dev/sdb1
sudo cryptsetup luksOpen /dev/sdb1 guardrail-db-encrypted
sudo mkfs.ext4 /dev/mapper/guardrail-db-encrypted

# 2. Mount and set permissions
sudo mkdir -p /mnt/guardrail-db
sudo mount /dev/mapper/guardrail-db-encrypted /mnt/guardrail-db
sudo chown 999:999 /mnt/guardrail-db  # PostgreSQL user

# 3. Update docker-compose to use the encrypted mount
# In docker-compose.production.yml:
# services:
#   postgres:
#     volumes:
#       - /mnt/guardrail-db:/var/lib/postgresql/data
```

#### Option B: PostgreSQL pgcrypto (Column-Level Encryption)

For additional defence-in-depth on specific columns containing Restricted data:

```sql
-- Enable the pgcrypto extension
CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- Example: Encrypt a sensitive column
-- (Use for fields like sanctions_status, kyc_documents, etc.)
UPDATE credentials SET
  value = pgp_sym_encrypt(value::text, current_setting('app.encryption_key'))
WHERE credential_type IN ('sanctions_status', 'kyc_document');

-- Decrypt when querying:
SELECT pgp_sym_decrypt(value::bytea, current_setting('app.encryption_key'))
FROM credentials WHERE identity_id = $1;
```

> **Note:** Column-level encryption adds complexity and prevents database-level indexing on encrypted columns. Use it only for the most sensitive fields as a defense-in-depth measure on top of volume encryption.

### 3.3 Redis Encryption at Rest

#### Cloud-Managed Redis

| Provider | Encryption at Rest | Configuration |
|---|---|---|
| **Azure Cache for Redis** | Enabled by default (Premium/Enterprise tiers) | No action needed |
| **AWS ElastiCache** | Enable `at-rest-encryption-enabled` at creation | `--at-rest-encryption-enabled` |
| **GCP Memorystore** | Enabled by default | No action needed |

#### Self-Hosted Redis

Redis does not natively support encryption at rest. Options:

1. **Volume encryption** (LUKS): Same approach as PostgreSQL above.
2. **Redis with TLS** (in-transit encryption):

```yaml
# docker-compose.production.yml
services:
  redis:
    image: redis:7-alpine
    command: >
      redis-server
      --tls-port 6380
      --port 0
      --tls-cert-file /tls/redis.crt
      --tls-key-file /tls/redis.key
      --tls-ca-cert-file /tls/ca.crt
      --tls-auth-clients optional
      --requirepass ${REDIS_PASSWORD}
    volumes:
      - /mnt/guardrail-redis-encrypted:/data
      - ./tls/redis:/tls:ro
```

## 4. Encryption in Transit (Supplementary)

While primarily an encryption-at-rest document, the following in-transit encryption is also required:

### 4.1 PostgreSQL SSL

```yaml
# docker-compose.production.yml - PostgreSQL with SSL
services:
  postgres:
    image: postgres:16-alpine
    command: >
      -c ssl=on
      -c ssl_cert_file=/var/lib/postgresql/server.crt
      -c ssl_key_file=/var/lib/postgresql/server.key
      -c ssl_ca_file=/var/lib/postgresql/ca.crt
    environment:
      POSTGRES_PASSWORD: ${DB_PASSWORD}
    volumes:
      - /mnt/guardrail-db-encrypted:/var/lib/postgresql/data
      - ./tls/postgres:/var/lib/postgresql:ro
```

Update `DATABASE_URL` to require SSL:

```
DATABASE_URL=postgresql://guardrail:PASSWORD@postgres:5432/guardrail?sslmode=require
```

### 4.2 Inter-Service TLS / mTLS

For service-to-service encryption (currently HTTP), deploy a service mesh or TLS terminating proxy:

**Option A: Traefik with auto-TLS (simplest)**

```yaml
services:
  traefik:
    image: traefik:v3.0
    command:
      - "--providers.docker=true"
      - "--entrypoints.websecure.address=:443"
      - "--certificatesresolvers.letsencrypt.acme.email=ssl@guardrail.dev"
      - "--certificatesresolvers.letsencrypt.acme.storage=/acme/acme.json"
      - "--certificatesresolvers.letsencrypt.acme.httpchallenge.entrypoint=web"
```

**Option B: Linkerd / Istio service mesh (production-grade mTLS)**

Provides automatic mTLS between all services with zero code changes.

## 5. Key Management

| Key Type | Provider Recommendation | Rotation |
|---|---|---|
| Volume encryption keys (LUKS) | Hardware Security Module (HSM) or cloud KMS | Annually |
| Database encryption keys (managed) | Cloud provider KMS (auto-managed) | Provider-managed |
| Column encryption keys (pgcrypto) | Vault / Azure Key Vault / AWS SSM | Quarterly |
| TLS certificates | Let's Encrypt (auto-renew) or internal CA | 90 days (auto) |
| Redis AUTH password | Secret manager | Per `KEY_ROTATION_RUNBOOK.md` |

## 6. Verification Checklist

Use this checklist to verify encryption-at-rest compliance:

```markdown
## Encryption at Rest Verification — Date: ___

### PostgreSQL
- [ ] Managed database encryption enabled
  - Provider: ___
  - Encryption type: (Provider-managed / CMK)
  - Key ID: ___
- [ ] OR volume-level encryption (LUKS/dm-crypt) on data directory
  - Encryption algorithm: AES-256
  - Verified with: `sudo cryptsetup status guardrail-db-encrypted`
- [ ] SSL/TLS enabled for client connections
  - Verified with: `psql "sslmode=require" -c "SHOW ssl;"`

### Redis
- [ ] Managed Redis encryption enabled
  - Provider: ___
- [ ] OR volume-level encryption on data directory
- [ ] AUTH password configured (not default)
- [ ] TLS enabled for client connections (if available)

### Backups
- [ ] Database backups are encrypted
  - Encryption method: ___
  - Key management: ___
- [ ] Backup encryption key is separate from database encryption key

### Evidence
- [ ] Screenshot/CLI output of encryption configuration saved
- [ ] Date of last verification: ___
- [ ] Verified by: ___
```

## 7. Implementation Priority

| Step | Task | SOC 2 Impact | Effort |
|---|---|---|---|
| 1 | Enable cloud-managed DB encryption (if using managed DB) | **Closes CC6.1 gap** | 1 hour |
| 2 | Enable cloud-managed Redis encryption | Closes CC6.1 gap | 1 hour |
| 3 | Configure PostgreSQL SSL | Strengthens CC6.7 | 2-4 hours |
| 4 | Configure Redis TLS + AUTH | Strengthens CC6.7 | 2-4 hours |
| 5 | Set up LUKS volumes (if self-hosted) | Closes CC6.1 gap | 4-8 hours |
| 6 | Add column-level encryption for Restricted data | Defense-in-depth | 1-2 days |
| 7 | Deploy service mesh for inter-service mTLS | Closes CC6.7 gap | 2-3 days |

---

**Approved By:** _________________________ (Engineering Lead)  
**Date:** _________________________
