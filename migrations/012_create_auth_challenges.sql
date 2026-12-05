CREATE TABLE IF NOT EXISTS auth_challenges (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    stellar_address VARCHAR(56) NOT NULL,
    nonce VARCHAR(64) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_auth_challenges_address ON auth_challenges(stellar_address);
CREATE INDEX idx_auth_challenges_created ON auth_challenges(created_at);

ALTER TABLE attestations ADD COLUMN IF NOT EXISTS expiry_warned BOOLEAN DEFAULT false;
ALTER TABLE attestations ADD COLUMN IF NOT EXISTS status VARCHAR(20) DEFAULT 'active';
ALTER TABLE credit_reports ADD COLUMN IF NOT EXISTS tier VARCHAR(20);
ALTER TABLE proof_requests ADD COLUMN IF NOT EXISTS error_message TEXT;
