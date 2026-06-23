-- 1. Enum lookup table for the 5 tiers
CREATE TABLE flushline_tiers (
    tier VARCHAR(10) PRIMARY KEY,
    cycle_count INTEGER NOT NULL DEFAULT 0,
    CONSTRAINT check_valid_tier CHECK (tier IN ('Ten', 'Jack', 'Queen', 'King', 'Ace'))
);

-- Seed metadata table
INSERT INTO flushline_tiers (tier) VALUES ('Ten'), ('Jack'), ('Queen'), ('King'), ('Ace');

-- 2. Core accounts table
CREATE TABLE flushline_accounts (
    id UUID PRIMARY KEY,
    owner VARCHAR(255) NOT NULL,
    tier VARCHAR(10) REFERENCES flushline_tiers(tier),
    current_pts INTEGER NOT NULL DEFAULT 0,
    cycle_count INTEGER NOT NULL DEFAULT 0,
    graduated BOOLEAN NOT NULL DEFAULT FALSE,
    -- Microsecond-precision epoch timestamp to track queue entry position
    entered_tier_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM clock_timestamp()) * 1000000)::BIGINT,
    
    CONSTRAINT check_current_pts_range CHECK (current_pts >= 0),
    CONSTRAINT check_cycle_count_range CHECK (cycle_count >= 0)
);

-- 3. Highly optimized index for FIFO queue queries
-- This allows O(1) Index-Only scans for finding the front of the queue
CREATE INDEX idx_flushline_accounts_queue 
ON flushline_accounts (tier, entered_tier_at ASC, id ASC) 
WHERE graduated = FALSE;

-- Index for searching accounts by owner
CREATE INDEX idx_flushline_accounts_owner ON flushline_accounts (owner);

-- Index for active graduations tracking
CREATE INDEX idx_flushline_accounts_graduated ON flushline_accounts (id) WHERE graduated = TRUE;

-- 4. Outbox table for transactional event delivery
CREATE TABLE flushline_outbox (
    event_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    account_id UUID NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    processed BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE INDEX idx_flushline_outbox_unprocessed ON flushline_outbox(created_at) WHERE processed = FALSE;
