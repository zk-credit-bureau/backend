CREATE TABLE IF NOT EXISTS pool_positions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pool_id UUID NOT NULL REFERENCES lending_pools(id),
    user_id UUID NOT NULL REFERENCES users(id),
    type VARCHAR(20) NOT NULL CHECK (type IN ('deposit', 'borrow')),
    amount BIGINT NOT NULL DEFAULT 0,
    active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_pool_positions_pool ON pool_positions(pool_id);
CREATE INDEX idx_pool_positions_user ON pool_positions(user_id);
CREATE INDEX idx_pool_positions_active ON pool_positions(active) WHERE active = true;

ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS total_interest_earned BIGINT DEFAULT 0;
ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS current_apy_bps INTEGER DEFAULT 0;
ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS active_credit_lines INTEGER DEFAULT 0;
ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS stats_updated_at TIMESTAMP WITH TIME ZONE;
ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS base_rate_bps INTEGER NOT NULL DEFAULT 200;
ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS optimal_utilization_bps INTEGER NOT NULL DEFAULT 8000;
ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS slope1_bps INTEGER NOT NULL DEFAULT 400;
ALTER TABLE lending_pools ADD COLUMN IF NOT EXISTS slope2_bps INTEGER NOT NULL DEFAULT 7500;
