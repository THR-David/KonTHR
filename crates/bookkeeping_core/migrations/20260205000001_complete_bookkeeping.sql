-- Complete bookkeeping schema upgrade for Swedish Enskild Firma & Paperless-ngx integration

-- 1. Company settings & Paperless-ngx configuration (singleton row id = 1)
CREATE TABLE IF NOT EXISTS company_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    company_name TEXT NOT NULL DEFAULT 'Min Enskilda Firma',
    org_number TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    postal_code TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    vat_reporting_period TEXT NOT NULL DEFAULT 'yearly' CHECK (vat_reporting_period IN ('monthly', 'quarterly', 'yearly')),
    accounting_method TEXT NOT NULL DEFAULT 'kontantmetoden' CHECK (accounting_method IN ('kontantmetoden', 'fakturametoden')),
    paperless_url TEXT NOT NULL DEFAULT '',
    paperless_token TEXT NOT NULL DEFAULT '',
    paperless_inbox_tag TEXT NOT NULL DEFAULT '',
    paperless_booked_tag TEXT NOT NULL DEFAULT 'bokförd',
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO company_settings (id) VALUES (1);

-- 2. Opening balances (#IB) per fiscal year and account
CREATE TABLE IF NOT EXISTS opening_balances (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    fiscal_year_id INTEGER NOT NULL REFERENCES fiscal_years(id) ON DELETE CASCADE,
    account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    amount TEXT NOT NULL, -- Signed SEK string, e.g. "1234.56" (debit) or "-1234.56" (credit)
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(fiscal_year_id, account_id)
);

CREATE INDEX IF NOT EXISTS idx_opening_balances_fy ON opening_balances(fiscal_year_id);
CREATE INDEX IF NOT EXISTS idx_opening_balances_account ON opening_balances(account_id);

-- 3. Add is_closed to fiscal_years
ALTER TABLE fiscal_years ADD COLUMN is_closed BOOLEAN NOT NULL DEFAULT 0;

-- 4. Rebuild verifiers table:
--    - Scope UNIQUE(fiscal_year_id, series, number) per fiscal year
--    - Add is_locked, corrected_by_id, paperless_doc_id, paperless_doc_title
CREATE TABLE verifiers_v2 (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    series TEXT NOT NULL,
    number INTEGER NOT NULL,
    transaction_date TEXT NOT NULL,
    registration_date TEXT NOT NULL,
    description TEXT NOT NULL,
    external_reference TEXT,
    fiscal_year_id INTEGER REFERENCES fiscal_years(id) ON DELETE SET NULL,
    is_locked BOOLEAN NOT NULL DEFAULT 0,
    corrected_by_id INTEGER REFERENCES verifiers_v2(id) ON DELETE SET NULL,
    paperless_doc_id INTEGER,
    paperless_doc_title TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(fiscal_year_id, series, number)
);

INSERT INTO verifiers_v2 (
    id, series, number, transaction_date, registration_date, description,
    external_reference, fiscal_year_id, created_at, updated_at
)
SELECT
    id, series, number, transaction_date, registration_date, description,
    external_reference, fiscal_year_id, created_at, updated_at
FROM verifiers;

DROP TABLE verifiers;
ALTER TABLE verifiers_v2 RENAME TO verifiers;

CREATE INDEX IF NOT EXISTS idx_verifiers_series ON verifiers(series);
CREATE INDEX IF NOT EXISTS idx_verifiers_transaction_date ON verifiers(transaction_date);
CREATE INDEX IF NOT EXISTS idx_verifiers_description ON verifiers(description);
CREATE INDEX IF NOT EXISTS idx_verifiers_fiscal_year ON verifiers(fiscal_year_id);
CREATE INDEX IF NOT EXISTS idx_verifiers_paperless ON verifiers(paperless_doc_id);

-- 5. Local file attachments (underlag/kvitton fallback when not in Paperless-ngx)
CREATE TABLE IF NOT EXISTS attachments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    verifier_id INTEGER NOT NULL REFERENCES verifiers(id) ON DELETE CASCADE,
    filename TEXT NOT NULL,
    content_type TEXT NOT NULL,
    storage_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_attachments_verifier ON attachments(verifier_id);

-- 6. Fix minor seed issues & add essential BAS accounts for Swedish Enskild Firma
UPDATE accounts SET description = 'Kontorsmaterial och trycksaker' WHERE account_number = 6000;
UPDATE accounts SET account_type = 'Revenue' WHERE account_number = 8300;

INSERT OR IGNORE INTO accounts (account_number, name, account_type, description) VALUES
(1220, 'Inventarier och verktyg', 'Asset', 'Anläggningstillgångar'),
(1460, 'Lager av handelsvaror', 'Asset', 'Varulager'),
(1630, 'Avräkning för skatter och avgifter (skattekonto)', 'Asset', 'Skattekonto hos Skatteverket'),
(1710, 'Förutbetalda hyreskostnader', 'Asset', 'Interimsfordran'),
(1940, 'Övriga bankkonton', 'Asset', 'Sparkonto / extra bankkonto'),
(2012, 'Avräkning för skatter och avgifter (skattekonto)', 'Equity', 'Privata skatter/F-skatt'),
(2013, 'Övriga egna uttag', 'Equity', 'Egna uttag ur enskild firma'),
(2018, 'Övriga egna insättningar', 'Equity', 'Egna insättningar i enskild firma'),
(2019, 'Årets resultat, delägare 1', 'Equity', 'Årets resultat enskild firma'),
(2611, 'Utgående moms på försäljning inom Sverige, 25%', 'Liability', 'Utgående moms 25%'),
(2620, 'Utgående moms, 12%', 'Liability', 'Utgående moms 12%'),
(2621, 'Utgående moms på försäljning inom Sverige, 12%', 'Liability', 'Utgående moms 12%'),
(2630, 'Utgående moms, 6%', 'Liability', 'Utgående moms 6%'),
(2631, 'Utgående moms på försäljning inom Sverige, 6%', 'Liability', 'Utgående moms 6%'),
(2641, 'Debiterad ingående moms', 'Liability', 'Avdragsgill ingående moms'),
(2650, 'Redovisningskonto för moms', 'Liability', 'Momsredovisning mot Skatteverket'),
(3002, 'Försäljning inom Sverige, 12% moms', 'Revenue', 'Försäljning 12% moms'),
(3003, 'Försäljning inom Sverige, 6% moms', 'Revenue', 'Försäljning 6% moms'),
(3004, 'Försäljning inom Sverige, momsfri', 'Revenue', 'Momsfri försäljning'),
(3010, 'Försäljning tjänster, 25% moms', 'Revenue', 'Tjänsteförsäljning 25%'),
(3041, 'Försäljning tjänster inom Sverige, 25% moms', 'Revenue', 'Tjänster 25%'),
(3042, 'Försäljning tjänster inom Sverige, 12% moms', 'Revenue', 'Tjänster 12%'),
(3043, 'Försäljning tjänster inom Sverige, 6% moms', 'Revenue', 'Tjänster 6%'),
(3590, 'Övriga sidointäkter', 'Revenue', 'Sidointäkter'),
(3990, 'Övriga ersättningar och intäkter', 'Revenue', 'Övriga rörelseintäkter'),
(4010, 'Inköp material och varor', 'Expense', 'Varuinköp'),
(5400, 'Förbrukningsinventarier och förbrukningsmaterial', 'Expense', 'Inventarier under halvt prisbasbelopp'),
(5460, 'Förbrukningsmaterial', 'Expense', 'Förbrukningsmaterial'),
(5611, 'Drivmedel för personbilar', 'Expense', 'Drivmedel'),
(5615, 'Leasing av personbilar', 'Expense', 'Leasing'),
(6110, 'Kontorsmateriel', 'Expense', 'Kontorsmateriel'),
(6212, 'Mobiltelefon', 'Expense', 'Mobilabonnemang'),
(6230, 'Datakommunikation', 'Expense', 'Bredband och internet'),
(6250, 'Postbefordran', 'Expense', 'Porto och frakt'),
(6310, 'Företagsförsäkringar', 'Expense', 'Försäkringar'),
(6530, 'Redovisningstjänster', 'Expense', 'Bokföring och redovisning'),
(6540, 'IT-tjänster', 'Expense', 'Programvara, domäner, molntjänster'),
(6550, 'Konsultarvoden', 'Expense', 'Konsulttjänster'),
(6970, 'Tidningar, tidskrifter och facklitteratur', 'Expense', 'Facklitteratur'),
(6991, 'Övriga externa kostnader, avdragsgilla', 'Expense', 'Övriga avdragsgilla kostnader'),
(6992, 'Övriga externa kostnader, ej avdragsgilla', 'Expense', 'Ej avdragsgilla kostnader'),
(7830, 'Avskrivningar på maskiner och inventarier', 'Expense', 'Avskrivningar'),
(8310, 'Ränteintäkter från omsättningstillgångar', 'Revenue', 'Ränteintäkter'),
(8410, 'Räntekostnader för långfristiga skulder', 'Expense', 'Räntekostnader'),
(8423, 'Räntekostnader för skatter och avgifter', 'Expense', 'Kostnadsränta skattekonto'),
(8999, 'Årets resultat', 'Expense', 'Bokslutskonto för årets resultat');
