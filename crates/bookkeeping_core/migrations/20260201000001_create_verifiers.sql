-- Create verifiers (verifikat) table
-- A verifier is a voucher containing one or more accounting transactions

CREATE TABLE IF NOT EXISTS verifiers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    series TEXT NOT NULL,
    number INTEGER NOT NULL,
    transaction_date TEXT NOT NULL,  -- Stored as ISO 8601 date string (YYYY-MM-DD)
    registration_date TEXT NOT NULL,  -- Stored as ISO 8601 datetime string with UTC timezone
    description TEXT NOT NULL,
    external_reference TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    
    -- Ensure unique combination of series and number
    UNIQUE(series, number)
);

-- Index for faster lookups by series
CREATE INDEX IF NOT EXISTS idx_verifiers_series ON verifiers(series);

-- Index for faster lookups by transaction date
CREATE INDEX IF NOT EXISTS idx_verifiers_transaction_date ON verifiers(transaction_date);

-- Index for full-text search on description
CREATE INDEX IF NOT EXISTS idx_verifiers_description ON verifiers(description);
