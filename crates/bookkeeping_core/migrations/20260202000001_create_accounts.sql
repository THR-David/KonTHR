-- Create accounts table for Swedish chart of accounts (BAS-plan)
CREATE TABLE IF NOT EXISTS accounts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_number INTEGER NOT NULL UNIQUE,
    name TEXT NOT NULL,
    account_type TEXT NOT NULL CHECK(account_type IN ('Asset', 'Liability', 'Equity', 'Revenue', 'Expense')),
    description TEXT,
    active BOOLEAN NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_accounts_number ON accounts(account_number);
CREATE INDEX idx_accounts_type ON accounts(account_type);
CREATE INDEX idx_accounts_active ON accounts(active);

-- Seed with common BAS accounts (simplified set for testing)
-- Full BAS plan has 100+ accounts, here's a working subset

-- ASSETS (Tillgångar) 1000-1999
INSERT INTO accounts (account_number, name, account_type, description) VALUES
(1510, 'Kundfordringar', 'Asset', 'Fordringar på kunder'),
(1910, 'Kassa', 'Asset', 'Kontanter'),
(1920, 'Plusgiro', 'Asset', 'Plusgirokonto'),
(1930, 'Företagskonto/checkkonto/bankkonto', 'Asset', 'Bankkonto');

-- EQUITY (Eget kapital) 2000-2099
INSERT INTO accounts (account_number, name, account_type, description) VALUES
(2010, 'Eget kapital', 'Equity', 'Eget kapital'),
(2091, 'Balanserad vinst eller förlust', 'Equity', 'Tidigare års resultat'),
(2099, 'Årets resultat', 'Equity', 'Innevarande års resultat');

-- LIABILITIES (Skulder) 2100-2999
INSERT INTO accounts (account_number, name, account_type, description) VALUES
(2440, 'Leverantörsskulder', 'Liability', 'Skulder till leverantörer'),
(2510, 'Skatteskulder', 'Liability', 'Skatt på företagets vinst'),
(2610, 'Utgående moms', 'Liability', 'Moms 25%'),
(2640, 'Ingående moms', 'Liability', 'Avdragsgill moms');

-- REVENUE (Intäkter) 3000-3999
INSERT INTO accounts (account_number, name, account_type, description) VALUES
(3000, 'Försäljning varor och tjänster', 'Revenue', 'Försäljning inkl moms'),
(3001, 'Försäljning varor och tjänster, momsfri', 'Revenue', 'Försäljning utan moms'),
(3740, 'Öresutjämning', 'Revenue', 'Avrundning');

-- EXPENSES (Kostnader) 4000-8999
INSERT INTO accounts (account_number, name, account_type, description) VALUES
(4000, 'Inköp varor och material', 'Expense', 'Inköp av varor'),
(5010, 'Lokalhyra', 'Expense', 'Hyra för lokaler'),
(5090, 'Förbrukningsinventarier och förbrukningsmaterial', 'Expense', 'Mindre inventarier'),
(5410, 'Förbrukade inköp', 'Expense', 'Förbrukade varor'),
(5800, 'Resor', 'Expense', 'Resor'),
(5900, 'Annonsering och reklam', 'Expense', 'Marknadsföring'),
(6000, 'Kontorsmaterial', 'Expense', 'Kontorsm

aterial och trycksaker'),
(6071, 'Telefon', 'Expense', 'Telefonkostnader'),
(6090, 'Bankkostnader', 'Expense', 'Avgifter och kostnader'),
(6570, 'Bankkostnader', 'Expense', 'Bankkostnader'),
(7010, 'Löner till tjänstemän', 'Expense', 'Löner'),
(7210, 'Arbetsgivaravgifter', 'Expense', 'Sociala avgifter'),
(7510, 'Företagsförsäkringar', 'Expense', 'Försäkringar'),
(8300, 'Ränteintäkter från bankkonton', 'Expense', 'Ränteintäkter'),
(8400, 'Räntekostnader för skulder', 'Expense', 'Räntekostnader');
