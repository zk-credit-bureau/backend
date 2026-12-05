CREATE TABLE attestations (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    tier VARCHAR(20) NOT NULL,
    score_commitment VARCHAR(64) NOT NULL,
    proof_hash VARCHAR(64) NOT NULL,
    issued_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,
    on_chain_tx VARCHAR(128),
    nonce BIGINT NOT NULL DEFAULT 0,
    active BOOLEAN NOT NULL DEFAULT true
);

CREATE INDEX idx_attestations_user_id ON attestations(user_id);
CREATE INDEX idx_attestations_active ON attestations(active) WHERE active = true;
CREATE INDEX idx_attestations_expires_at ON attestations(expires_at);
