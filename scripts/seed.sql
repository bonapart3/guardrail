-- GuardRail Seed Data
-- Safe to run multiple times.

-- Default organization
INSERT INTO organizations (id, name, slug, metadata)
VALUES ('00000000-0000-0000-0000-000000000001', 'GuardRail Demo', 'demo', '{"tier": "free"}')
ON CONFLICT (id) DO NOTHING;

-- System identity for internal operations
INSERT INTO identities (id, identity_type, display_name, metadata, organization_id)
VALUES ('00000000-0000-0000-0000-000000000001', 'AGENT', 'System', '{"internal": true}', '00000000-0000-0000-0000-000000000001')
ON CONFLICT (id) DO NOTHING;

-- Demo admin user
-- Password: admin123
INSERT INTO users (id, email, password_hash, role, organization_id, identity_id)
VALUES (
    '00000000-0000-0000-0000-000000000002',
    'admin@guardrail.dev',
    '$argon2id$v=19$m=65536,t=3,p=4$c29tZXNhbHQ$RdescudvJCsgt3ub+b+dWRWJTmaaJObG',
    'ADMIN',
    '00000000-0000-0000-0000-000000000001',
    NULL
)
ON CONFLICT (email) DO NOTHING;
