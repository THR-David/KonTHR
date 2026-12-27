-- Bank CSV Reconciliation (Bankavstämning) & Mileage Log (Körjournal)

CREATE TABLE IF NOT EXISTS bank_transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    booking_date TEXT NOT NULL,          -- YYYY-MM-DD
    description TEXT NOT NULL,
    amount_ore INTEGER NOT NULL,         -- Signed ören (+ inbetalning, - utbetalning)
    balance_ore INTEGER,                 -- Optional bank running balance in ören
    reference TEXT NOT NULL DEFAULT '',
    dedup_key TEXT NOT NULL UNIQUE,      -- Prevents duplicate imports of same bank row
    verifier_id INTEGER REFERENCES verifiers(id) ON DELETE SET NULL,
    ignored BOOLEAN NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_bank_tx_date ON bank_transactions(booking_date);
CREATE INDEX IF NOT EXISTS idx_bank_tx_verifier ON bank_transactions(verifier_id);

CREATE TABLE IF NOT EXISTS mileage_trips (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    fiscal_year_id INTEGER REFERENCES fiscal_years(id) ON DELETE SET NULL,
    trip_date TEXT NOT NULL,             -- YYYY-MM-DD
    from_location TEXT NOT NULL,
    to_location TEXT NOT NULL,
    purpose TEXT NOT NULL,
    distance_km REAL NOT NULL,
    rate_per_mil_ore INTEGER NOT NULL DEFAULT 2500, -- 25.00 SEK/mil (Skatteverket standard)
    amount_ore INTEGER NOT NULL,
    verifier_id INTEGER REFERENCES verifiers(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_mileage_fy ON mileage_trips(fiscal_year_id);
CREATE INDEX IF NOT EXISTS idx_mileage_date ON mileage_trips(trip_date);
