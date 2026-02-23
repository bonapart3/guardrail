-- Add token_version to users table for instantaneous revocation
ALTER TABLE users ADD COLUMN token_version INTEGER NOT NULL DEFAULT 1;

-- Add index for user lookup by ID
-- (Assuming index already exists on id as it is likely PK)
