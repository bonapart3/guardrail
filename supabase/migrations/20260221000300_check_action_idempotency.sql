-- Idempotency store for /api/v1/check request deduplication.
CREATE TABLE IF NOT EXISTS check_action_idempotency (
    idempotency_key VARCHAR(255) NOT NULL,
    identity_id UUID NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
    request_hash VARCHAR(64) NOT NULL,
    response_json JSONB NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,

    PRIMARY KEY (idempotency_key, identity_id)
);

CREATE INDEX IF NOT EXISTS idx_check_action_idempotency_expires
    ON check_action_idempotency(expires_at);
