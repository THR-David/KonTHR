<p align="left">
  <img src="frontend/public/logo.svg" alt="KonTHR Logo" width="64" height="64" />
</p>

# KonTHR

**Self-hosted Swedish bookkeeping for *Enskild Firma*** — built in **Rust (Axum + SQLite)** and **React + TypeScript**, with full **SIE4 import/export**, **Paperless-ngx receipt integration**, and a one-line **Proxmox VE LXC Helper Script**.

---

## Quick Install on Proxmox VE (One-Liner)

Run this directly in your **Proxmox VE host shell** to create an unprivileged Debian 12 LXC container (1 vCPU, 512 MB RAM, 8 GB disk) and install **KonTHR** automatically:

```bash
bash -c "$(curl -fsSL https://raw.githubusercontent.com/THR-David/KonTHR/main/deploy/proxmox-lxc/proxmox-ct.sh)"
```

Already have a Debian/Ubuntu LXC and want to install KonTHR inside it?
```bash
bash -c "$(curl -fsSL https://raw.githubusercontent.com/THR-David/KonTHR/main/deploy/proxmox-lxc/lxc-install-from-github.sh)"
```

Update an existing KonTHR LXC anytime (preserves database, receipts, and `/etc/konthr.env`):
```bash
konthr-update
```

---

## Features

- **Exact öre arithmetic (`i64`)** — zero floating-point rounding drift in double-entry validation, reports, or SIE4 exports.
- **Bokföringslagen (BFL) compliance** — atomic balanced verifiers, strict fiscal-year date validation, automatic locking on booking, and one-click **Rättelseverifikat (Storno)**.
- **Custom Bookkeeping Templates (*Bokföringsmallar*)** — pre-seeded with 12 Swedish *Enskild Firma* templates, fully editable, with one-click **"Spara som mall"** from any existing verifikat and automatic usage sorting.
- **Swedish Customer Invoicing (*Fakturor & Kundregister*)** — legally compliant Swedish A4 invoices (PDF/print with F-skatt, VAT-nr, Bankgiro/Plusgiro/Swish, VAT breakdown by rate) with one-click **Markera betald & Bokför**.
- **Paperless-ngx Integration & Smart Autofill** — built-in receipt inbox with **split-screen PDF preview + booking form**, automatic Swedish OCR extraction (total amount, VAT rate, invoice number, date), automatic keyword matching against your templates & past booking history, and automatic `bokförd` tagging.
- **Bank CSV Reconciliation & Smart Bank Rules (*Bankavstämning & Bankregler*)** — optional CSV import for Swedbank, Handelsbanken, SEB, Nordea, Länsförsäkringar, etc., auto-matching `1930` entries, custom direction-aware rules (text or account number → template), and 1-click **Snabb-bokför** or pre-filled booking on unmatched rows.
- **Skatteverket `eSKD` XML (incl. EU Reverse-Charge) & `SRU` Export** — download official `momsdeklaration_*.xml` (including EU `Ruta 20/21/30`), 1-click VAT settlement (`2610–2649 → 2650`), and official **`INFO.SRU` + `BLANKETTER.SRU`** files for direct NE-bilaga upload to Skatteverket *Filöverföring*.
- **Guided Year-End Closing & New-Year Equity Rollover (*Årsbokslut & Nyår*)** — year-end checklist (balanced verifiers, open VAT accounts, unbooked mileage, fixed assets reminder), 1-click **Bokför årets resultat** (`8999 ↔ 2019`), automatic `#IB` carry-forward to the next year, and 1-click **Nyårsomföring** (`2011–2019 → 2010`) so owner withdrawals/deposits start at `0,00 kr` on Jan 1.
- **Mileage Log (*Körjournal*)** — optional log for business trips in your private car (`25 kr/mil` tax-free) with CSV export and 1-click booking (`5800` / `2018`).
- **Local Attachments with Inline PDF/Image Preview** — upload and preview PDFs/images directly inside every verifikat.
- **Full SIE4 Import & Export** — official `#SIETYP 4` and `#FORMAT PC8` (CP437 with `å, ä, ö`), including `#KONTO`, `#IB`, `#UB`, `#RES`, `#RAR`, `#VER`, and `#TRANS`.
- **6 Swedish Reports (Print/PDF + CSV Export)**:
  - *Resultaträkning* (BAS-grouped)
  - *Balansräkning* (with `#IB`, calculated result, and balance check)
  - *Huvudbok* (per-account general ledger with running balance)
  - *Råbalans* (trial balance: IB, Debit, Credit, Change, UB)
  - *Momsrapport* (Skatteverket Ruta 05, 10, 11, 12, 48, 49 with period filter)
  - *NE-bilaga (K1)* summary (B1–B16 & R1–R11)
- **Full `.tar.gz` Backup & 1-Click Web Restore** — download a complete backup (`VACUUM INTO` SQLite snapshot + all local attachments) or restore/migrate it straight into any KonTHR server in one click from the UI, plus automatic nightly 03:00 cron backups in the LXC.
- **Optional Password Protection** — set `APP_PASSWORD` in `/etc/konthr.env` to enable HMAC-signed cookie authentication, or leave empty behind Tailscale / Authelia / LAN.

---

## Connecting Paperless-ngx

1. Open Paperless-ngx → your user profile → copy your **API Auth Token**.
2. Open **KonTHR → Inställningar**:
   - **Paperless-ngx URL**: e.g. `http://192.168.1.50:8000`
   - **API Auth Token**: paste your token
   - **Inkorgs-tagg** *(optional)*: e.g. `bokföring`
   - **Tagg efter bokföring**: e.g. `bokförd`
3. Save and click **Testa anslutning**.

---

## Migrating Local Data to Your Proxmox LXC

If you already imported your SIE4 files and receipts locally in `data/`, you can copy them straight into your Proxmox LXC:

```bash
# On your local machine — build bundle with your data included:
./deploy/proxmox-lxc/build-lxc-bundle.sh --with-data
scp konthr-lxc-bundle.tar.gz root@<LXC-IP>:/tmp/
ssh root@<LXC-IP> 'cd /tmp && tar -xzf konthr-lxc-bundle.tar.gz && cd konthr && ./install.sh'
```

---

## Docker Compose (Alternative)

```bash
docker compose up -d --build
```

## Local Development

```bash
./run-web.sh
```
- Backend API: `http://127.0.0.1:3001`
- Frontend dev server: `http://localhost:5173`

## License

MIT OR Apache-2.0
