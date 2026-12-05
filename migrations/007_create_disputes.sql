CREATE TABLE disputes (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    challenger_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    subject_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    attestation_id UUID REFERENCES attestations(id) ON DELETE SET NULL,
    reason VARCHAR(30) NOT NULL,
    description TEXT NOT NULL,
    evidence_hash VARCHAR(64),
    status VARCHAR(20) NOT NULL DEFAULT 'open',
    resolution_note TEXT,
    resolved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    filed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    resolved_at TIMESTAMPTZ
);

CREATE INDEX idx_disputes_challenger_id ON disputes(challenger_id);
CREATE INDEX idx_disputes_subject_id ON disputes(subject_id);
CREATE INDEX idx_disputes_status ON disputes(status);
