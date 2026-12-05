CREATE TABLE lending_pools (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(255) NOT NULL,
    asset VARCHAR(20) NOT NULL,
    total_deposits BIGINT NOT NULL DEFAULT 0,
    total_borrows BIGINT NOT NULL DEFAULT 0,
    available_liquidity BIGINT NOT NULL DEFAULT 0,
    utilization_rate DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    base_interest_rate_bps INTEGER NOT NULL,
    liquidation_threshold_bps INTEGER NOT NULL,
    base_ltv_bps INTEGER NOT NULL,
    reserve_factor_bps INTEGER NOT NULL DEFAULT 1000,
    active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_lending_pools_active ON lending_pools(active) WHERE active = true;
CREATE INDEX idx_lending_pools_asset ON lending_pools(asset);
