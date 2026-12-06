CREATE TABLE password_reset_tokens (
    id          UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ NOT NULL,
    used_at     TIMESTAMPTZ
);

-- Reset requests are rate limited by counting a user's tokens created after
-- some timestamp.
CREATE INDEX idx_password_reset_tokens_user_id_created_at
    ON password_reset_tokens(user_id, created_at);
