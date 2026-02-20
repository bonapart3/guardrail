# Security Best Practices Guide

## Production Deployment Checklist

### ✅ Implemented Security Measures

#### Network Security
- [x] All internal services bound to `127.0.0.1` (localhost only)
- [x] Database (Postgres) not exposed to public internet
- [x] Cache (Redis) not exposed to public internet  
- [x] OPA (Policy Agent) not exposed to public internet
- [x] Internal microservices (ports 3001-3004) not exposed

#### Application Security
- [x] CORS removed from internal services
- [x] Cryptographically secure JWT secret (256-bit)
- [x] Cryptographically secure NextAuth secret (256-bit)
- [x] Service-to-service authentication secret generated
- [x] API Gateway enforces authentication (JWT/API Key)
- [x] Rate limiting enabled on API Gateway

#### Data Security
- [x] Passwords hashed with Argon2
- [x] Database credentials use strong passwords
- [x] Secrets stored in `.env` (not committed to git)

### 🔄 Recommended Before Production

#### Infrastructure
- [x] **Enable Docker user namespaces** - Run containers as non-root
  - Status (2026-02-20): Implemented non-root runtime users (`10001:10001`) for custom backend containers in Dockerfiles + compose.  
    Remaining host hardening: enable Docker daemon `userns-remap` in production nodes.
  ```yaml
  # Add to docker-compose.yml services
  user: "1000:1000"  # Non-root user
  ```

- [x] **Enable read-only root filesystem** where possible
  - Status (2026-02-20): Implemented for backend services + API gateway with `/tmp` mounted as `tmpfs`.
  ```yaml
  read_only: true
  tmpfs:
    - /tmp
  ```

- [x] **Drop unnecessary capabilities**
  - Status (2026-02-20): Implemented for backend services + API gateway (`cap_drop: [ALL]`, `no-new-privileges`).
  ```yaml
  cap_drop:
    - ALL
  cap_add:
    - NET_BIND_SERVICE  # Only if needed
  ```

- [x] **Set resource limits**
  - Status (2026-02-20): Implemented CPU/memory limits/reservations for backend services + API gateway via compose deploy resources.
  ```yaml
  deploy:
    resources:
      limits:
        cpus: '0.5'
        memory: 512M
  ```

#### Application
- [x] **Implement service-to-service auth middleware**
  - API Gateway adds `X-Service-Auth` header
  - Internal services validate header against `SERVICE_AUTH_SECRET`
  - Status (2026-02-20): Implemented in gateway proxy signing/headers + internal service middleware validation.

- [x] **Add request signing** for critical operations
  - Sign withdrawal/transfer requests
  - Validate signatures on backend
  - Status (2026-02-20): Implemented HMAC request signing (`X-Service-Signature` + `X-Service-Timestamp`) and backend verification on internal APIs.

- [x] **Implement audit logging**
  - Log all authentication attempts
  - Log all policy decisions
  - Log all blockchain anchoring events
  - Status (2026-02-20): Auth attempts logged in API gateway; policy decisions recorded in movement ledger; anchoring events logged/persisted.

#### Secrets Management
- [ ] **Migrate to cloud secret manager**
  - AWS Secrets Manager
  - Google Secret Manager
  - HashiCorp Vault
  - Status (2026-02-20): **Partial** (documented plan exists; runtime integration still pending).

- [ ] **Implement secret rotation**
  - Rotate JWT secrets every 90 days
  - Rotate database passwords every 30 days
  - Rotate API keys on compromise
  - Status (2026-02-20): **Missing** (policy documented; automation/runbook still pending).

#### Monitoring & Alerting
- [ ] **Set up intrusion detection**
  - Falco for container runtime security
  - OSSEC for host-based IDS
  - Status (2026-02-20): **Missing**.

- [ ] **Configure security event logging**
  - Send logs to SIEM (Splunk/ELK)
  - Alert on suspicious patterns
  - Status (2026-02-20): **Partial** (structured service logging exists; SIEM pipeline/alerts still pending).

- [ ] **Implement health monitoring**
  - Prometheus + Grafana
  - Alert on service failures
  - Status (2026-02-20): **Partial** (health endpoints/checks exist; metrics + alerting stack pending).

### 🚨 Critical Security Gaps (If Not Addressed)

1. **Database Encryption at Rest**
   - **Risk:** Database files stored unencrypted
   - **Impact:** If disk is compromised, data is readable
   - **Mitigation:** Enable PostgreSQL encryption or use encrypted volumes

2. **TLS/HTTPS Not Enforced**
   - **Risk:** Traffic between services is unencrypted
   - **Impact:** Man-in-the-middle attacks possible
   - **Mitigation:** Use mTLS or deploy behind HTTPS load balancer

3. **Container Runtime Hardening Not Fully Enforced Across All Containers**
   - **Risk:** Data plane/infrastructure containers still need tailored hardening profiles
   - **Impact:** Remaining breakout blast radius in non-app containers
   - **Mitigation:** Extend least-privilege hardening to Postgres/Redis/Frontend where compatible and mirror controls in production orchestration

### 📋 Compliance Considerations

#### SOC 2 Type II
- ✅ Access controls implemented
- ✅ Encryption in transit (via HTTPS in production)
- ⚠️  Encryption at rest (requires database-level encryption)
- ⚠️  Audit logging (requires SIEM integration)

#### GDPR
- ✅ User data deletion capability (soft delete in database)
- ⚠️  Data export capability (needs implementation)
- ⚠️  Consent management (needs implementation)

#### PCI DSS (if handling payments)
- ✅ Strong cryptography (Argon2, 256-bit secrets)
- ⚠️  Network segmentation (requires firewall rules)
- ⚠️  Vulnerability scanning (requires automated scanning)

---

**Last Updated:** 2026-02-20
**Security Level:** Production-Ready (with caveats)
**Recommended Action:** Complete secrets manager/rotation and monitoring+SIEM rollout before public launch
