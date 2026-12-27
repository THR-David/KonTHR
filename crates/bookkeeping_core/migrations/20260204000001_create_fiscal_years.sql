-- Create fiscal_years (räkenskapsår) table
-- Represents accounting periods for separating different years

CREATE TABLE IF NOT EXISTS fiscal_years (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    start_date TEXT NOT NULL,  -- ISO 8601 date (YYYY-MM-DD)
    end_date TEXT NOT NULL,    -- ISO 8601 date (YYYY-MM-DD)
    description TEXT NOT NULL, -- e.g., "Räkenskapsår 2024"
    is_active BOOLEAN NOT NULL DEFAULT 0, -- Only one fiscal year should be active at a time
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    
    -- Ensure dates are valid
    CHECK(start_date < end_date)
);

-- Index for finding active fiscal year
CREATE INDEX IF NOT EXISTS idx_fiscal_years_active ON fiscal_years(is_active);

-- Index for date range queries
CREATE INDEX IF NOT EXISTS idx_fiscal_years_dates ON fiscal_years(start_date, end_date);
