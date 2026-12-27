-- Custom Verifier Templates (Bokföringsmallar) with Paperless-ngx keyword matching

CREATE TABLE IF NOT EXISTS verifier_templates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    default_series TEXT NOT NULL DEFAULT 'A',
    category TEXT NOT NULL DEFAULT 'inköp',
    match_keywords TEXT NOT NULL DEFAULT '',
    usage_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS verifier_template_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    template_id INTEGER NOT NULL REFERENCES verifier_templates(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0,
    account_number INTEGER NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('debit', 'credit')),
    amount_mode TEXT NOT NULL CHECK (
        amount_mode IN ('total', 'net_25', 'vat_25', 'net_12', 'vat_12', 'net_6', 'vat_6', 'vat_25_of_total', 'fixed', 'remainder')
    ),
    fixed_amount TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_template_lines_template ON verifier_template_lines(template_id);

-- Seed practical Swedish Enskild Firma starter templates (all editable/deletable by user)

-- 1. Inköp 25% moms (Förbrukningsmaterial)
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Inköp 25% moms (Material/Verktyg)', 'Inköp förbrukningsinventarier/material inkl. 25% moms', 'A', 'inköp', 'bauhaus,biltema,jula,hornbach,clas ohlson,beijer,k-rauta,byxmax,byggmax,granngården');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 5400, 'debit', 'net_25', 'Inköp exkl. moms' FROM verifier_templates WHERE name = 'Inköp 25% moms (Material/Verktyg)'
UNION ALL SELECT id, 1, 2641, 'debit', 'vat_25', 'Ingående moms 25%' FROM verifier_templates WHERE name = 'Inköp 25% moms (Material/Verktyg)'
UNION ALL SELECT id, 2, 1930, 'credit', 'total', 'Betalning företagskonto' FROM verifier_templates WHERE name = 'Inköp 25% moms (Material/Verktyg)';

-- 2. Privat utlägg 25% moms
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Privat utlägg 25% moms', 'Företagsinköp betalt med privata pengar (egen insättning 2018)', 'A', 'inköp', 'utlägg,privat');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 5400, 'debit', 'net_25', 'Inköp exkl. moms' FROM verifier_templates WHERE name = 'Privat utlägg 25% moms'
UNION ALL SELECT id, 1, 2641, 'debit', 'vat_25', 'Ingående moms 25%' FROM verifier_templates WHERE name = 'Privat utlägg 25% moms'
UNION ALL SELECT id, 2, 2018, 'credit', 'total', 'Privat utlägg (egen insättning)' FROM verifier_templates WHERE name = 'Privat utlägg 25% moms';

-- 3. Drivmedel 25% moms
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Drivmedel 25% moms', 'Bensin, diesel eller laddning med 25% moms', 'A', 'inköp', 'circle k,okq8,preem,st1,ingo,shell,diesel,bensin,drivmedel,tankning');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 5611, 'debit', 'net_25', 'Drivmedel exkl. moms' FROM verifier_templates WHERE name = 'Drivmedel 25% moms'
UNION ALL SELECT id, 1, 2641, 'debit', 'vat_25', 'Ingående moms 25%' FROM verifier_templates WHERE name = 'Drivmedel 25% moms'
UNION ALL SELECT id, 2, 1930, 'credit', 'total', 'Betalning företagskonto' FROM verifier_templates WHERE name = 'Drivmedel 25% moms';

-- 4. IT-tjänster / Programvara 25% moms
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('IT-tjänster 25% moms', 'Svenska IT-tjänster, domäner, mobil eller bredband inkl. 25% moms', 'A', 'inköp', 'telia,telenor,tre,tele2,bahnhof,loopia,one.com,dustin,inet,komplett,webhallen,kjell');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 6540, 'debit', 'net_25', 'IT-tjänst exkl. moms' FROM verifier_templates WHERE name = 'IT-tjänster 25% moms'
UNION ALL SELECT id, 1, 2641, 'debit', 'vat_25', 'Ingående moms 25%' FROM verifier_templates WHERE name = 'IT-tjänster 25% moms'
UNION ALL SELECT id, 2, 1930, 'credit', 'total', 'Betalning företagskonto' FROM verifier_templates WHERE name = 'IT-tjänster 25% moms';

-- 5. Tjänsteinköp EU/Utland (omvänd moms 25%)
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('EU/Utland omvänd moms 25%', 'Utländska moln-/SaaS-tjänster utan moms på fakturan', 'A', 'inköp', 'hetzner,cloudflare,openai,anthropic,github,google cloud,digitalocean,aws,adobe,stripe');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 4535, 'debit', 'total', 'Inköp tjänst utland' FROM verifier_templates WHERE name = 'EU/Utland omvänd moms 25%'
UNION ALL SELECT id, 1, 1930, 'credit', 'total', 'Betalning bank' FROM verifier_templates WHERE name = 'EU/Utland omvänd moms 25%'
UNION ALL SELECT id, 2, 2645, 'debit', 'vat_25_of_total', 'Beräknad ingående moms 25%' FROM verifier_templates WHERE name = 'EU/Utland omvänd moms 25%'
UNION ALL SELECT id, 3, 2614, 'credit', 'vat_25_of_total', 'Utgående moms omvänd 25%' FROM verifier_templates WHERE name = 'EU/Utland omvänd moms 25%';

-- 6. Försäkring (momsfri)
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Företagsförsäkring (momsfri)', 'Försäkringspremie utan moms (6310 / 1930)', 'A', 'inköp', 'försäkring,länsförsäkringar,if skadeförsäkring,trygg-hansa,folksam,dina försäkringar');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 6310, 'debit', 'total', 'Företagsförsäkring' FROM verifier_templates WHERE name = 'Företagsförsäkring (momsfri)'
UNION ALL SELECT id, 1, 1930, 'credit', 'total', 'Betalning företagskonto' FROM verifier_templates WHERE name = 'Företagsförsäkring (momsfri)';

-- 7. Lokalhyra / El 25% moms
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Lokalhyra / El 25% moms', 'Hyra, el eller lokal med 25% moms', 'A', 'inköp', 'hyra,lokalhyra,vattenfall,e.on,eon,fortum,ellevio,elnät');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 5010, 'debit', 'net_25', 'Lokal/El exkl. moms' FROM verifier_templates WHERE name = 'Lokalhyra / El 25% moms'
UNION ALL SELECT id, 1, 2641, 'debit', 'vat_25', 'Ingående moms 25%' FROM verifier_templates WHERE name = 'Lokalhyra / El 25% moms'
UNION ALL SELECT id, 2, 1930, 'credit', 'total', 'Betalning företagskonto' FROM verifier_templates WHERE name = 'Lokalhyra / El 25% moms';

-- 8. Lånebetalning (amortering + ränta)
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Lånebetalning (amortering + ränta)', 'Företagslån: amortering (2350) + räntekostnad (8400) från bank (1930)', 'A', 'lån', 'låneavisering,amortering,ränta,företagslån,landshypotek,almi');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 2350, 'debit', 'fixed', 'Amortering (justera vid behov)' FROM verifier_templates WHERE name = 'Lånebetalning (amortering + ränta)'
UNION ALL SELECT id, 1, 8400, 'debit', 'remainder', 'Räntekostnad' FROM verifier_templates WHERE name = 'Lånebetalning (amortering + ränta)'
UNION ALL SELECT id, 2, 1930, 'credit', 'total', 'Betalning företagskonto' FROM verifier_templates WHERE name = 'Lånebetalning (amortering + ränta)';

-- 9. Försäljning 25% moms
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Försäljning 25% moms', 'Inbetalning försäljning med 25% utgående moms', 'KU', 'försäljning', 'försäljning,kundfaktura,inbetalning');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 1930, 'debit', 'total', 'Inbetalning bank' FROM verifier_templates WHERE name = 'Försäljning 25% moms'
UNION ALL SELECT id, 1, 3001, 'credit', 'net_25', 'Försäljning exkl. moms' FROM verifier_templates WHERE name = 'Försäljning 25% moms'
UNION ALL SELECT id, 2, 2611, 'credit', 'vat_25', 'Utgående moms 25%' FROM verifier_templates WHERE name = 'Försäljning 25% moms';

-- 10. Eget uttag & Egen insättning
INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Eget uttag', 'Uttag från företagskonto till privatkonto (2013 / 1930)', 'A', 'eget', 'eget uttag');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 2013, 'debit', 'total', 'Eget uttag' FROM verifier_templates WHERE name = 'Eget uttag'
UNION ALL SELECT id, 1, 1930, 'credit', 'total', 'Utbetalning företagskonto' FROM verifier_templates WHERE name = 'Eget uttag';

INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Egen insättning', 'Privat insättning till företagskonto (1930 / 2018)', 'A', 'eget', 'egen insättning');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 1930, 'debit', 'total', 'Insättning företagskonto' FROM verifier_templates WHERE name = 'Egen insättning'
UNION ALL SELECT id, 1, 2018, 'credit', 'total', 'Egen insättning' FROM verifier_templates WHERE name = 'Egen insättning';

INSERT OR IGNORE INTO verifier_templates (name, description, default_series, category, match_keywords)
VALUES ('Bankavgift', 'Bankkostnad utan moms (6570 / 1930)', 'A', 'övrigt', 'bankavgift,bankkostnad,kortavgift,swishavgift');
INSERT INTO verifier_template_lines (template_id, position, account_number, side, amount_mode, description)
SELECT id, 0, 6570, 'debit', 'total', 'Bankkostnad' FROM verifier_templates WHERE name = 'Bankavgift'
UNION ALL SELECT id, 1, 1930, 'credit', 'total', 'Betalning företagskonto' FROM verifier_templates WHERE name = 'Bankavgift';
