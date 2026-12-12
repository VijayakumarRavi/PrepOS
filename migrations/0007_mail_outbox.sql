CREATE TABLE mail_outbox (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    payload JSONB NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    available_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ
);

CREATE INDEX idx_mail_outbox_available ON mail_outbox (available_at, id);
CREATE INDEX idx_mail_outbox_expiry ON mail_outbox (expires_at) WHERE expires_at IS NOT NULL;
