-- Migration: auth hardening
-- Adds last_revoked_at to users and token_version to refresh tokens
-- Adds SESSION_REVOKED to event_type enum

ALTER TYPE event_type ADD VALUE 'SESSION_REVOKED';

ALTER TABLE users ADD COLUMN last_revoked_at TIMESTAMPTZ;

ALTER TABLE auth_refresh_tokens ADD COLUMN token_version INTEGER NOT NULL DEFAULT 0;
