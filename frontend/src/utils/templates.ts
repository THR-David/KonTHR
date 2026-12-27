import type { Account, NewVerifierLine } from '../types/models';

export interface BookingTemplate {
  id: string;
  name: string;
  category: 'inköp' | 'försäljning' | 'eget' | 'övrigt';
  description: string;
  vatRate: number; // 0, 0.06, 0.12, 0.25
  defaultCounterAccount: number; // Expense/revenue/equity account number
  defaultPaymentAccount: number; // Usually 1930 (Företagskonto) or 2018 (Egen insättning)
  defaultVatAccount?: number;
  direction: 'purchase' | 'sale' | 'withdrawal' | 'deposit' | 'reverse_charge_eu';
}

export const SWEDISH_TEMPLATES: BookingTemplate[] = [
  {
    id: 'purchase_25',
    name: 'Inköp 25% moms',
    category: 'inköp',
    description: 'Inköp betalt från företagskonto (1930) med 25% ingående moms (2641)',
    vatRate: 0.25,
    defaultCounterAccount: 5400,
    defaultPaymentAccount: 1930,
    defaultVatAccount: 2641,
    direction: 'purchase',
  },
  {
    id: 'private_outlay_25',
    name: 'Privat utlägg 25% moms',
    category: 'inköp',
    description: 'Företagsinköp betalt med privat kort/pengar (mot 2018 Egen insättning)',
    vatRate: 0.25,
    defaultCounterAccount: 5400,
    defaultPaymentAccount: 2018,
    defaultVatAccount: 2641,
    direction: 'purchase',
  },
  {
    id: 'purchase_12',
    name: 'Inköp 12% moms',
    category: 'inköp',
    description: 'Hotell, livsmedel, restaurang med 12% moms',
    vatRate: 0.12,
    defaultCounterAccount: 5800,
    defaultPaymentAccount: 1930,
    defaultVatAccount: 2641,
    direction: 'purchase',
  },
  {
    id: 'purchase_6',
    name: 'Inköp 6% moms',
    category: 'inköp',
    description: 'Tåg/kollektivtrafik, böcker, facklitteratur med 6% moms',
    vatRate: 0.06,
    defaultCounterAccount: 5800,
    defaultPaymentAccount: 1930,
    defaultVatAccount: 2641,
    direction: 'purchase',
  },
  {
    id: 'purchase_eu_reverse',
    name: 'Tjänsteinköp EU/Utland (omvänd moms 25%)',
    category: 'inköp',
    description: 'Utländska moln-/IT-tjänster utan moms på fakturan (4535 + 2645 / 2614 + 1930)',
    vatRate: 0.25,
    defaultCounterAccount: 4535,
    defaultPaymentAccount: 1930,
    direction: 'reverse_charge_eu',
  },
  {
    id: 'purchase_0',
    name: 'Inköp utan moms',
    category: 'inköp',
    description: 'Försäkring, bankavgift eller momsfri kostnad',
    vatRate: 0,
    defaultCounterAccount: 6310,
    defaultPaymentAccount: 1930,
    direction: 'purchase',
  },
  {
    id: 'sale_25',
    name: 'Försäljning 25% moms',
    category: 'försäljning',
    description: 'Inbetalning för såld tjänst eller vara med 25% utgående moms (2611)',
    vatRate: 0.25,
    defaultCounterAccount: 3001,
    defaultPaymentAccount: 1930,
    defaultVatAccount: 2611,
    direction: 'sale',
  },
  {
    id: 'sale_12',
    name: 'Försäljning 12% moms',
    category: 'försäljning',
    description: 'Försäljning med 12% utgående moms (2621)',
    vatRate: 0.12,
    defaultCounterAccount: 3002,
    defaultPaymentAccount: 1930,
    defaultVatAccount: 2621,
    direction: 'sale',
  },
  {
    id: 'sale_6',
    name: 'Försäljning 6% moms',
    category: 'försäljning',
    description: 'Försäljning med 6% utgående moms (2631)',
    vatRate: 0.06,
    defaultCounterAccount: 3003,
    defaultPaymentAccount: 1930,
    defaultVatAccount: 2631,
    direction: 'sale',
  },
  {
    id: 'owner_withdrawal',
    name: 'Eget uttag',
    category: 'eget',
    description: 'Överföring från företagskonto till privatkonto (2013 / 1930)',
    vatRate: 0,
    defaultCounterAccount: 2013,
    defaultPaymentAccount: 1930,
    direction: 'withdrawal',
  },
  {
    id: 'owner_deposit',
    name: 'Egen insättning',
    category: 'eget',
    description: 'Privat insättning in till företagskontot (1930 / 2018)',
    vatRate: 0,
    defaultCounterAccount: 2018,
    defaultPaymentAccount: 1930,
    direction: 'deposit',
  },
  {
    id: 'bank_fee',
    name: 'Bankavgift',
    category: 'övrigt',
    description: 'Bankkostnader utan moms (6570 / 1930)',
    vatRate: 0,
    defaultCounterAccount: 6570,
    defaultPaymentAccount: 1930,
    direction: 'purchase',
  },
];

function findAccountId(accounts: Account[], preferredNumber: number, fallbacks: number[] = []): number {
  for (const num of [preferredNumber, ...fallbacks]) {
    const found = accounts.find((a) => a.accountNumber === num);
    if (found) return found.id;
  }
  return 0;
}

function toSek(ore: number): string {
  return (ore / 100).toFixed(2);
}

/**
 * Generates exact öre-balanced transaction lines from a Swedish booking template and total SEK amount (inkl. moms).
 */
export function buildTemplateLines(
  template: BookingTemplate,
  totalSekStr: string,
  accounts: Account[],
  overrideCounterAccountId?: number,
  overridePaymentAccountId?: number,
): NewVerifierLine[] {
  const parsed = parseFloat(totalSekStr.replace(',', '.'));
  if (!isFinite(parsed) || parsed <= 0) return [];

  const totalOre = Math.round(parsed * 100);
  const paymentId =
    overridePaymentAccountId ||
    findAccountId(accounts, template.defaultPaymentAccount, [1930, 1920, 1910]);
  const counterId =
    overrideCounterAccountId ||
    findAccountId(accounts, template.defaultCounterAccount, [
      template.direction === 'sale' ? 3000 : 6991,
    ]);

  if (template.direction === 'reverse_charge_eu') {
    const vatOre = Math.round(totalOre * 0.25);
    const outVatId = findAccountId(accounts, 2614, [2611, 2610]);
    const inVatId = findAccountId(accounts, 2645, [2641, 2640]);
    return [
      { accountId: counterId, amount: toSek(totalOre), description: 'Inköp tjänst utland' },
      { accountId: paymentId, amount: toSek(-totalOre), description: 'Betalning bank' },
      { accountId: inVatId, amount: toSek(vatOre), description: 'Beräknad ingående moms 25%' },
      { accountId: outVatId, amount: toSek(-vatOre), description: 'Utgående moms omvänd 25%' },
    ];
  }

  const vatFallbacks =
    template.defaultVatAccount === 2641
      ? [2640]
      : template.defaultVatAccount === 2611
      ? [2610]
      : template.defaultVatAccount === 2621
      ? [2620]
      : template.defaultVatAccount === 2631
      ? [2630]
      : [];
  const vatId = template.defaultVatAccount
    ? findAccountId(accounts, template.defaultVatAccount, vatFallbacks)
    : 0;

  if (template.direction === 'purchase') {
    if (template.vatRate > 0 && vatId > 0) {
      const netOre = Math.round(totalOre / (1 + template.vatRate));
      const vatOre = totalOre - netOre;
      return [
        { accountId: counterId, amount: toSek(netOre), description: 'Kostnad exkl. moms' },
        { accountId: vatId, amount: toSek(vatOre), description: `Ingående moms ${Math.round(template.vatRate * 100)}%` },
        {
          accountId: paymentId,
          amount: toSek(-totalOre),
          description: template.defaultPaymentAccount === 2018 ? 'Privat utlägg (egen insättning)' : 'Betalning',
        },
      ];
    }
    return [
      { accountId: counterId, amount: toSek(totalOre), description: 'Kostnad' },
      { accountId: paymentId, amount: toSek(-totalOre), description: 'Betalning' },
    ];
  }

  if (template.direction === 'sale') {
    if (template.vatRate > 0 && vatId > 0) {
      const netOre = Math.round(totalOre / (1 + template.vatRate));
      const vatOre = totalOre - netOre;
      return [
        { accountId: paymentId, amount: toSek(totalOre), description: 'Inbetalning' },
        { accountId: counterId, amount: toSek(-netOre), description: 'Försäljning exkl. moms' },
        { accountId: vatId, amount: toSek(-vatOre), description: `Utgående moms ${Math.round(template.vatRate * 100)}%` },
      ];
    }
    return [
      { accountId: paymentId, amount: toSek(totalOre), description: 'Inbetalning' },
      { accountId: counterId, amount: toSek(-totalOre), description: 'Försäljning' },
    ];
  }

  if (template.direction === 'withdrawal') {
    return [
      { accountId: counterId, amount: toSek(totalOre), description: 'Eget uttag' },
      { accountId: paymentId, amount: toSek(-totalOre), description: 'Utbetalning bank' },
    ];
  }

  return [
    { accountId: paymentId, amount: toSek(totalOre), description: 'Insättning bank' },
    { accountId: counterId, amount: toSek(-totalOre), description: 'Egen insättning' },
  ];
}

export function formatSEK(amount: number, decimals = 2): string {
  return new Intl.NumberFormat('sv-SE', {
    style: 'currency',
    currency: 'SEK',
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(amount);
}

export function downloadCsv(filename: string, headers: string[], rows: (string | number)[][]) {
  const escape = (v: string | number) => {
    const s = String(v);
    if (s.includes(';') || s.includes('"') || s.includes('\n')) {
      return `"${s.replace(/"/g, '""')}"`;
    }
    return s;
  };
  const csv = [
    '\uFEFF' + headers.map(escape).join(';'),
    ...rows.map((r) => r.map(escape).join(';')),
  ].join('\r\n');
  const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}
