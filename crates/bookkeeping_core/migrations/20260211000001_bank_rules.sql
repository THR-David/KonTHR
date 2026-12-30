-- Smart Bank Reconciliation Rules (Bankregler) + SJV / Jordbruksverket tax-free grant template

CREATE TABLE IF NOT EXISTS bank_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    pattern TEXT NOT NULL,
    direction TEXT NOT NULL DEFAULT 'any' CHECK (direction IN ('any', 'in', 'out')),
    template_id INTEGER NOT NULL REFERENCES verifier_templates(id) ON DELETE CASCADE,
    description_override TEXT NOT NULL DEFAULT '',
    priority INTEGER NOT NULL DEFAULT 100,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_bank_rules_priority ON bank_rules(priority, id);

-- Ensure BAS 3989 (Övriga erhållna bidrag) exists for Jordbruksverket / EU grants
INSERT OR IGNORE INTO accounts (account_number, name, account_type, active)
VALUES (3989, 'Övriga erhållna bidrag', 'Revenue', 1);

-- Seed tax-free Jordbruksverket / SJV grant template (1930 Debet / 3989 Kredit)
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES (
    'Bidrag / Jordbruksstöd (momsfritt)',
    'Momsfritt bidrag/stöd från Jordbruksverket (SJV) eller EU-stöd (1930 / 3989)',
    'A',
    'försäljning',
    'stöd sjv,jordbruksverket,sjv,gårdsstöd,kompensationsstöd,eu-stöd'
);

INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, fixed_amount, description)
SELECT id, 0, 1930, 'debit', 'total', '', 'Inbetalning stöd/bidrag'
FROM verifier_templates WHERE name = 'Bidrag / Jordbruksstöd (momsfritt)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id)
UNION ALL
SELECT id, 1, 3989, 'credit', 'total', '', 'Erhållet bidrag/stöd (momsfritt)'
FROM verifier_templates WHERE name = 'Bidrag / Jordbruksstöd (momsfritt)'
  AND NOT EXISTS (SELECT 1 FROM verifier_template_lines WHERE template_id = verifier_templates.id);

-- Seed helpful starter bank rules (all fully editable/deletable by user)
INSERT INTO bank_rules (name, pattern, direction, template_id, description_override, priority)
SELECT
    'Stöd SJV (Jordbruksverket)',
    'stöd sjv,jordbruksverket,gårdsstöd,kompensationsstöd',
    'in',
    id,
    'Stöd Jordbruksverket (momsfritt)',
    10
FROM verifier_templates
WHERE name = 'Bidrag / Jordbruksstöd (momsfritt)'
  AND NOT EXISTS (SELECT 1 FROM bank_rules WHERE name = 'Stöd SJV (Jordbruksverket)');

INSERT INTO bank_rules (name, pattern, direction, template_id, description_override, priority)
SELECT
    'Bankavgift',
    'bankavgift,bankkostnad,kortavgift,swishavgift,paketpris,årsavgift',
    'out',
    id,
    '',
    20
FROM verifier_templates
WHERE name = 'Bankavgift'
  AND NOT EXISTS (SELECT 1 FROM bank_rules WHERE name = 'Bankavgift');
