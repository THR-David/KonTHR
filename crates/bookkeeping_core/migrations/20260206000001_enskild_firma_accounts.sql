-- Additional standard Swedish Enskild Firma BAS accounts (EU reverse-charge VAT, owner accounts)
INSERT OR IGNORE INTO accounts (account_number, name, account_type, description) VALUES
(2614, 'Utgående moms omvänd skattskyldighet, 25%', 'Liability', 'Beräknad utgående moms vid inköp av tjänster från utlandet (EU/utanför EU)'),
(2645, 'Beräknad ingående moms på förvärv från utlandet', 'Liability', 'Avdragsgill ingående moms vid omvänd skattskyldighet'),
(4535, 'Inköp av tjänster från annat EU-land, 25% moms', 'Expense', 'Tjänsteinköp inom EU med omvänd skattskyldighet'),
(4531, 'Inköp av tjänster från land utanför EU, 25% moms', 'Expense', 'Tjänsteinköp utanför EU med omvänd skattskyldighet'),
(2011, 'Egna varuuttag', 'Equity', 'Egna varuuttag enskild firma'),
(2017, 'Årets kapitaltillskott', 'Equity', 'Egna insättningar under året');
