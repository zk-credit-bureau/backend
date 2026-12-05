CREATE TABLE data_sources (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(255) NOT NULL,
    source_type VARCHAR(30) NOT NULL,
    endpoint VARCHAR(512) NOT NULL,
    api_key_ref VARCHAR(255),
    weight DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    active BOOLEAN NOT NULL DEFAULT true,
    last_fetched_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_data_sources_active ON data_sources(active) WHERE active = true;
CREATE UNIQUE INDEX idx_data_sources_name ON data_sources(name);
