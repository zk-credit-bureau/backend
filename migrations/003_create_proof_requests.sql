CREATE TABLE proof_requests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    circuit_id VARCHAR(64) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'pending',
    input_hash VARCHAR(64) NOT NULL,
    public_inputs JSONB NOT NULL DEFAULT '[]',
    proof_data TEXT,
    error_message TEXT,
    retries INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at TIMESTAMPTZ,
    completed_at TIMESTAMPTZ
);

CREATE INDEX idx_proof_requests_user_id ON proof_requests(user_id);
CREATE INDEX idx_proof_requests_status ON proof_requests(status);
CREATE INDEX idx_proof_requests_circuit_id ON proof_requests(circuit_id);
