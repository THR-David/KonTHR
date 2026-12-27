-- Fix fiscal_year_id constraint to use SET NULL instead of RESTRICT
-- This allows deleting fiscal years without breaking verifiers
-- SQLite doesn't support ALTER CONSTRAINT, so we need to recreate the table

-- Create new table with correct constraint
CREATE TABLE verifiers_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    series TEXT NOT NULL,
    number INTEGER NOT NULL,
    transaction_date TEXT NOT NULL,
    registration_date TEXT NOT NULL,
    description TEXT NOT NULL,
    external_reference TEXT,
    fiscal_year_id INTEGER REFERENCES fiscal_years(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(series, number)
);

-- Copy data from old table
INSERT INTO verifiers_new 
SELECT id, series, number, transaction_date, registration_date, description, 
       external_reference, fiscal_year_id, created_at, updated_at
FROM verifiers;

-- Drop old table
DROP TABLE verifiers;

-- Rename new table
ALTER TABLE verifiers_new RENAME TO verifiers;

-- Recreate indexes
CREATE INDEX idx_verifiers_series ON verifiers(series);
CREATE INDEX idx_verifiers_transaction_date ON verifiers(transaction_date);
CREATE INDEX idx_verifiers_description ON verifiers(description);
CREATE INDEX idx_verifiers_fiscal_year ON verifiers(fiscal_year_id);
