-- Add fiscal_year_id to verifiers table
-- Links each verifier to a specific fiscal year

ALTER TABLE verifiers ADD COLUMN fiscal_year_id INTEGER REFERENCES fiscal_years(id) ON DELETE RESTRICT;

-- Index for faster fiscal year filtering
CREATE INDEX IF NOT EXISTS idx_verifiers_fiscal_year ON verifiers(fiscal_year_id);
