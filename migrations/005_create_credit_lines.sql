CREATE TABLE credit_lines (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    borrower_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    pool_id UUID NOT NULL,
    amount BIGINT NOT NULL,
    outstanding_balance BIGINT NOT NULL DEFAULT 0,
    interest_rate_bps INTEGER NOT NULL,
    health_factor DOUBLE PRECISION NOT NULL DEFAULT 999.0,
    ltv_ratio DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    collateral_amount BIGINT NOT NULL DEFAULT 0,
    status VARCHAR(20) NOT NULL DEFAULT 'active',
    opened_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_payment_at TIMESTAMPTZ,
    maturity_at TIMESTAMPTZ
);

CREATE INDEX idx_credit_lines_borrower_id ON credit_lines(borrower_id);
CREATE INDEX idx_credit_lines_pool_id ON credit_lines(pool_id);
CREATE INDEX idx_credit_lines_status ON credit_lines(status);
CREATE INDEX idx_credit_lines_health_factor ON credit_lines(health_factor) WHERE status = 'active';
