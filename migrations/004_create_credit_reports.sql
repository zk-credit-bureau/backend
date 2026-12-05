CREATE TABLE credit_reports (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    data_sources JSONB NOT NULL DEFAULT '[]',
    raw_signals JSONB NOT NULL DEFAULT '[]',
    computed_score INTEGER NOT NULL,
    confidence DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    generated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX idx_credit_reports_user_id ON credit_reports(user_id);
CREATE INDEX idx_credit_reports_generated_at ON credit_reports(generated_at DESC);
