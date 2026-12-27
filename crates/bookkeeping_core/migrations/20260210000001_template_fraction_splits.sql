-- Support custom percentage & fraction splits (e.g. 2/3 business, 1/3 private) in verifier templates

PRAGMA foreign_keys = OFF;

CREATE TABLE verifier_template_lines_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    template_id INTEGER NOT NULL REFERENCES verifier_templates(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0,
    account_number INTEGER NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('debit', 'credit')),
    amount_mode TEXT NOT NULL CHECK (
        amount_mode IN (
            'total',
            'net_25',
            'vat_25',
            'net_12',
            'vat_12',
            'net_6',
            'vat_6',
            'vat_25_of_total',
            'pct_total',
            'pct_net_25',
            'pct_vat_25',
            'fixed',
            'remainder'
        )
    ),
    fixed_amount TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT ''
);

INSERT INTO verifier_template_lines_new (
    id, template_id, position, account_number, side, amount_mode, fixed_amount, description
)
SELECT id, template_id, position, account_number, side, amount_mode, fixed_amount, description
FROM verifier_template_lines;

DROP TABLE verifier_template_lines;
ALTER TABLE verifier_template_lines_new RENAME TO verifier_template_lines;
CREATE INDEX IF NOT EXISTS idx_template_lines_template ON verifier_template_lines(template_id);

PRAGMA foreign_keys = ON;

-- Ensure BAS 5020 (El för belysning) exists
INSERT OR IGNORE INTO accounts (account_number, name, account_type, active)
VALUES (5020, 'El för belysning', 'Expense', 1);

-- Narrow generic Lokalhyra template keywords so dedicated electric bill templates match electricity invoices
UPDATE verifier_templates
SET match_keywords = 'hyra,lokalhyra'
WHERE name = 'Lokalhyra / El 25% moms'
  AND match_keywords = 'hyra,lokalhyra,vattenfall,e.on,eon,fortum,ellevio,elnät';

-- Seed 2/3 business / 1/3 private electric bill templates (both company bank 1930 and private payment 2018)
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES (
    'Elräkning (2/3 företag, 1/3 privat — 1930)',
    'Elräkning betald från företagskontot där 2/3 är företagskostnad (5020 + 2641) och 1/3 eget uttag (2013). Ange hela fakturabeloppet.',
    'A',
    'inköp',
    'elräkning,elfaktura,vattenfall,e.on,eon,fortum,ellevio,elnät,tibber,bixia,skellefteå kraft,göteborg energi,elhandel'
);

INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, fixed_amount, description)
SELECT id, 0, 5020, 'debit', 'pct_net_25', '2/3', 'El företag (2/3 exkl. moms)'
FROM verifier_templates WHERE name = 'Elräkning (2/3 företag, 1/3 privat — 1930)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id)
UNION ALL
SELECT id, 1, 2641, 'debit', 'pct_vat_25', '2/3', 'Ingående moms 25% (2/3)'
FROM verifier_templates WHERE name = 'Elräkning (2/3 företag, 1/3 privat — 1930)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id)
UNION ALL
SELECT id, 2, 2013, 'debit', 'remainder', '', 'Privat andel el (1/3 eget uttag)'
FROM verifier_templates WHERE name = 'Elräkning (2/3 företag, 1/3 privat — 1930)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id)
UNION ALL
SELECT id, 3, 1930, 'credit', 'total', '', 'Betalning företagskonto (hela fakturan)'
FROM verifier_templates WHERE name = 'Elräkning (2/3 företag, 1/3 privat — 1930)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id);

INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES (
    'Elräkning (2/3 företag — betald privat → 2018)',
    'Elräkning betald från privatkonto där 2/3 bokförs på företaget (5020 + 2641) mot egen insättning (2018). Ange hela fakturabeloppet.',
    'A',
    'inköp',
    ''
);

INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, fixed_amount, description)
SELECT id, 0, 5020, 'debit', 'pct_net_25', '2/3', 'El företag (2/3 exkl. moms)'
FROM verifier_templates WHERE name = 'Elräkning (2/3 företag — betald privat → 2018)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id)
UNION ALL
SELECT id, 1, 2641, 'debit', 'pct_vat_25', '2/3', 'Ingående moms 25% (2/3)'
FROM verifier_templates WHERE name = 'Elräkning (2/3 företag — betald privat → 2018)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id)
UNION ALL
SELECT id, 2, 2018, 'credit', 'remainder', '', 'Privat utlägg el (2/3 egen insättning)'
FROM verifier_templates WHERE name = 'Elräkning (2/3 företag — betald privat → 2018)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id);
