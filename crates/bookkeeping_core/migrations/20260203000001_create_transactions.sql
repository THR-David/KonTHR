-- Create transactions table for double-entry bookkeeping
-- Each transaction links a verifier to an account with a debit or credit amount

CREATE TABLE IF NOT EXISTS transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    verifier_id INTEGER NOT NULL,
    account_id INTEGER NOT NULL,
    amount TEXT NOT NULL, -- Stored as text to avoid float precision issues (e.g., "1234.56")
    description TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    
    FOREIGN KEY (verifier_id) REFERENCES verifiers(id) ON DELETE CASCADE,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE RESTRICT
);

-- Indexes for performance
CREATE INDEX idx_transactions_verifier ON transactions(verifier_id);
CREATE INDEX idx_transactions_account ON transactions(account_id);
CREATE INDEX idx_transactions_created ON transactions(created_at);

-- Note: We validate balanced transactions (SUM(amount) = 0 per verifier_id) in application code
-- SQLite doesn't support CHECK constraints with subqueries, so we handle this in Rust
