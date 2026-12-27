-- Swedish Invoicing (Kundfakturor) & Customers (Kundregister) for KonTHR

-- 1. Extend company_settings with Swedish invoice payment & tax details
ALTER TABLE company_settings ADD COLUMN vat_number TEXT NOT NULL DEFAULT '';
ALTER TABLE company_settings ADD COLUMN f_skatt BOOLEAN NOT NULL DEFAULT 1;
ALTER TABLE company_settings ADD COLUMN bankgiro TEXT NOT NULL DEFAULT '';
ALTER TABLE company_settings ADD COLUMN plusgiro TEXT NOT NULL DEFAULT '';
ALTER TABLE company_settings ADD COLUMN bank_account TEXT NOT NULL DEFAULT '';
ALTER TABLE company_settings ADD COLUMN swish TEXT NOT NULL DEFAULT '';
ALTER TABLE company_settings ADD COLUMN email TEXT NOT NULL DEFAULT '';
ALTER TABLE company_settings ADD COLUMN phone TEXT NOT NULL DEFAULT '';
ALTER TABLE company_settings ADD COLUMN next_invoice_number INTEGER NOT NULL DEFAULT 1001;
ALTER TABLE company_settings ADD COLUMN default_payment_days INTEGER NOT NULL DEFAULT 30;

-- 2. Customers table (Kundregister)
CREATE TABLE IF NOT EXISTS customers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    org_number TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    postal_code TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    country TEXT NOT NULL DEFAULT 'Sverige',
    reference TEXT NOT NULL DEFAULT '',
    payment_terms_days INTEGER NOT NULL DEFAULT 30,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_customers_name ON customers(name);

-- 3. Invoices table (Kundfakturor)
CREATE TABLE IF NOT EXISTS invoices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    invoice_number INTEGER NOT NULL UNIQUE,
    customer_id INTEGER NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    fiscal_year_id INTEGER REFERENCES fiscal_years(id) ON DELETE SET NULL,
    issue_date TEXT NOT NULL,         -- YYYY-MM-DD
    due_date TEXT NOT NULL,           -- YYYY-MM-DD
    paid_date TEXT,                   -- YYYY-MM-DD when paid
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'sent', 'paid', 'cancelled')),
    our_reference TEXT NOT NULL DEFAULT '',
    your_reference TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    currency TEXT NOT NULL DEFAULT 'SEK',
    subtotal_ore INTEGER NOT NULL DEFAULT 0,
    vat_ore INTEGER NOT NULL DEFAULT 0,
    total_ore INTEGER NOT NULL DEFAULT 0,
    sent_verifier_id INTEGER REFERENCES verifiers(id) ON DELETE SET NULL,
    paid_verifier_id INTEGER REFERENCES verifiers(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_invoices_customer ON invoices(customer_id);
CREATE INDEX IF NOT EXISTS idx_invoices_status ON invoices(status);
CREATE INDEX IF NOT EXISTS idx_invoices_issue_date ON invoices(issue_date);

-- 4. Invoice line items (Fakturarader)
CREATE TABLE IF NOT EXISTS invoice_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    invoice_id INTEGER NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0,
    description TEXT NOT NULL,
    quantity TEXT NOT NULL DEFAULT '1',
    unit TEXT NOT NULL DEFAULT 'st',
    unit_price_ore INTEGER NOT NULL DEFAULT 0, -- Exkl. moms in ören
    vat_rate INTEGER NOT NULL DEFAULT 25 CHECK (vat_rate IN (0, 6, 12, 25)),
    line_net_ore INTEGER NOT NULL DEFAULT 0,
    line_vat_ore INTEGER NOT NULL DEFAULT 0,
    line_total_ore INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_invoice_lines_invoice ON invoice_lines(invoice_id);
