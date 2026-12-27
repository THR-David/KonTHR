import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  bookVatSettlement,
  getAccounts,
  getActiveFiscalYear,
  getBalanceSheet,
  getGeneralLedger,
  getIncomeStatement,
  getNeBilaga,
  getTrialBalance,
  getVatReport,
  neSruBlanketterDownloadUrl,
  neSruInfoDownloadUrl,
  vatEskdDownloadUrl,
} from '../api/client';
import { downloadCsv, formatSEK } from '../utils/templates';
import { Printer, Download, CheckCircle2, AlertTriangle, FileCode2, Sparkles } from 'lucide-react';

export type ReportTab =
  | 'income-statement'
  | 'balance-sheet'
  | 'general-ledger'
  | 'trial-balance'
  | 'vat'
  | 'ne-bilaga';

interface ReportsProps {
  initialTab?: ReportTab;
  initialAccountId?: number | null;
}

export default function Reports({ initialTab, initialAccountId }: ReportsProps) {
  const queryClient = useQueryClient();
  const [selectedReport, setSelectedReport] = useState<ReportTab>(
    initialTab || 'income-statement',
  );
  const [vatBookedNotice, setVatBookedNotice] = useState<string | null>(null);
  const [fromDate, setFromDate] = useState('');
  const [toDate, setToDate] = useState('');
  const [selectedAccountId, setSelectedAccountId] = useState<number>(initialAccountId || 0);
  const [vatPreset, setVatPreset] = useState<string>('year');

  useEffect(() => {
    if (initialTab) setSelectedReport(initialTab);
  }, [initialTab]);

  useEffect(() => {
    if (initialAccountId) {
      setSelectedAccountId(initialAccountId);
      setSelectedReport('general-ledger');
    }
  }, [initialAccountId]);

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const { data: accounts = [] } = useQuery({
    queryKey: ['accounts'],
    queryFn: () => getAccounts(false),
  });

  // Compute VAT date range from preset
  const fyYear = activeFy?.startDate.slice(0, 4) || new Date().getFullYear().toString();
  const computeVatDates = (): { from?: string; to?: string } => {
    if (vatPreset === 'year') return {};
    if (vatPreset === 'Q1') return { from: `${fyYear}-01-01`, to: `${fyYear}-03-31` };
    if (vatPreset === 'Q2') return { from: `${fyYear}-04-01`, to: `${fyYear}-06-30` };
    if (vatPreset === 'Q3') return { from: `${fyYear}-07-01`, to: `${fyYear}-09-30` };
    if (vatPreset === 'Q4') return { from: `${fyYear}-10-01`, to: `${fyYear}-12-31` };
    if (vatPreset === 'custom') return { from: fromDate || undefined, to: toDate || undefined };
    return {};
  };
  const vatRange = computeVatDates();

  const fyId = activeFy?.id;

  const { data: incomeStatement, isLoading: isLoadingInc } = useQuery({
    queryKey: ['incomeStatement', fyId, fromDate, toDate],
    queryFn: () => getIncomeStatement(fyId, fromDate || undefined, toDate || undefined),
    enabled: selectedReport === 'income-statement',
  });

  const { data: balanceSheet, isLoading: isLoadingBs } = useQuery({
    queryKey: ['balanceSheet', fyId, toDate],
    queryFn: () => getBalanceSheet(fyId, toDate || undefined),
    enabled: selectedReport === 'balance-sheet',
  });

  const effectiveAccountId =
    selectedAccountId || accounts.find((a) => a.accountNumber === 1930)?.id || accounts[0]?.id || 0;

  const { data: ledger, isLoading: isLoadingLedger } = useQuery({
    queryKey: ['generalLedger', effectiveAccountId, fyId, fromDate, toDate],
    queryFn: () =>
      getGeneralLedger(effectiveAccountId, fyId, fromDate || undefined, toDate || undefined),
    enabled: selectedReport === 'general-ledger' && effectiveAccountId > 0,
  });

  const { data: trialBalance, isLoading: isLoadingTb } = useQuery({
    queryKey: ['trialBalance', fyId, fromDate, toDate],
    queryFn: () => getTrialBalance(fyId, fromDate || undefined, toDate || undefined),
    enabled: selectedReport === 'trial-balance',
  });

  const { data: vatReport, isLoading: isLoadingVat } = useQuery({
    queryKey: ['vatReport', fyId, vatRange.from, vatRange.to],
    queryFn: () => getVatReport(fyId, vatRange.from, vatRange.to),
    enabled: selectedReport === 'vat',
  });

  const vatSettlementMutation = useMutation({
    mutationFn: () => {
      const bookingDate = vatRange.to || activeFy?.endDate || new Date().toISOString().split('T')[0];
      return bookVatSettlement({
        fiscalYearId: activeFy!.id,
        fromDate: vatRange.from,
        toDate: vatRange.to,
        bookingDate,
      });
    },
    onSuccess: (ver) => {
      queryClient.invalidateQueries({ queryKey: ['vatReport'] });
      queryClient.invalidateQueries({ queryKey: ['verifiers'] });
      queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
      queryClient.invalidateQueries({ queryKey: ['accountBalances'] });
      setVatBookedNotice(
        `Momsredovisning bokförd som verifikat ${ver.series}${ver.number} (${ver.transactionDate}) mot konto 2650!`,
      );
    },
  });

  const { data: neBilaga, isLoading: isLoadingNe } = useQuery({
    queryKey: ['neBilaga', fyId],
    queryFn: () => getNeBilaga(fyId),
    enabled: selectedReport === 'ne-bilaga',
  });

  const handleExportCsv = () => {
    if (selectedReport === 'income-statement' && incomeStatement) {
      const rows: (string | number)[][] = [];
      for (const g of incomeStatement.groups) {
        for (const a of g.accounts) {
          rows.push([g.title, a.accountNumber, a.accountName, a.balance.toFixed(2)]);
        }
      }
      rows.push(['Årets resultat', '', '', incomeStatement.netIncome.toFixed(2)]);
      downloadCsv(`resultatrakning_${fyYear}.csv`, ['Grupp', 'Konto', 'Kontonamn', 'Belopp'], rows);
    } else if (selectedReport === 'balance-sheet' && balanceSheet) {
      const rows: (string | number)[][] = [
        ...balanceSheet.assets.map((a) => ['Tillgångar', a.accountNumber, a.accountName, a.balance.toFixed(2)]),
        ...balanceSheet.equity.map((a) => ['Eget kapital', a.accountNumber, a.accountName, a.balance.toFixed(2)]),
        ['Eget kapital', '', 'Beräknat resultat', balanceSheet.calculatedResult.toFixed(2)],
        ...balanceSheet.liabilities.map((a) => ['Skulder', a.accountNumber, a.accountName, a.balance.toFixed(2)]),
      ];
      downloadCsv(`balansrakning_${fyYear}.csv`, ['Kategori', 'Konto', 'Kontonamn', 'Belopp'], rows);
    } else if (selectedReport === 'trial-balance' && trialBalance) {
      downloadCsv(
        `rabalans_${fyYear}.csv`,
        ['Konto', 'Namn', 'IB', 'Debet', 'Kredit', 'Förändring', 'UB'],
        trialBalance.rows.map((r) => [
          r.accountNumber,
          r.accountName,
          r.openingBalance.toFixed(2),
          r.periodDebit.toFixed(2),
          r.periodCredit.toFixed(2),
          r.periodChange.toFixed(2),
          r.closingBalance.toFixed(2),
        ]),
      );
    } else if (selectedReport === 'general-ledger' && ledger) {
      downloadCsv(
        `huvudbok_${ledger.accountNumber}_${fyYear}.csv`,
        ['Datum', 'Ver.nr', 'Beskrivning', 'Debet', 'Kredit', 'Saldo'],
        ledger.entries.map((e) => [
          e.transactionDate,
          e.verifierRef,
          e.description,
          e.debit.toFixed(2),
          e.credit.toFixed(2),
          e.runningBalance.toFixed(2),
        ]),
      );
    } else if (selectedReport === 'ne-bilaga' && neBilaga) {
      downloadCsv(
        `ne_bilaga_${fyYear}.csv`,
        ['Ruta', 'Beskrivning', 'Belopp'],
        [...neBilaga.balanceLines, ...neBilaga.incomeLines].map((l) => [
          l.boxCode,
          l.label,
          l.amount.toFixed(2),
        ]),
      );
    }
  };

  const tabs: { id: ReportTab; label: string }[] = [
    { id: 'income-statement', label: 'Resultaträkning' },
    { id: 'balance-sheet', label: 'Balansräkning' },
    { id: 'general-ledger', label: 'Huvudbok' },
    { id: 'trial-balance', label: 'Råbalans' },
    { id: 'vat', label: 'Momsrapport' },
    { id: 'ne-bilaga', label: 'NE-bilaga (K1)' },
  ];

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 no-print">
        <div>
          <h1 className="text-2xl font-bold text-white">Rapporter</h1>
          <p className="text-xs text-zinc-400 mt-1">
            {activeFy
              ? `${activeFy.description} (${activeFy.startDate} – ${activeFy.endDate})`
              : 'Inget aktivt räkenskapsår'}
          </p>
        </div>

        <div className="flex items-center gap-2.5">
          {selectedReport !== 'vat' && (
            <button
              onClick={handleExportCsv}
              className="flex items-center gap-1.5 px-3.5 py-2 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-xl text-xs font-medium text-zinc-200"
            >
              <Download size={14} /> Exportera CSV
            </button>
          )}
          <button
            onClick={() => window.print()}
            className="flex items-center gap-1.5 px-3.5 py-2 bg-blue-600 hover:bg-blue-500 rounded-xl text-xs font-semibold text-white"
          >
            <Printer size={14} /> Skriv ut / PDF
          </button>
        </div>
      </div>

      {/* Tabs + Date Filters */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden print-card">
        <div className="border-b border-zinc-800 px-3 pt-2 flex flex-wrap items-center justify-between gap-3 no-print">
          <nav className="flex flex-wrap gap-1">
            {tabs.map((t) => (
              <button
                key={t.id}
                onClick={() => setSelectedReport(t.id)}
                className={`px-4 py-2.5 text-xs font-semibold border-b-2 transition-colors ${
                  selectedReport === t.id
                    ? 'border-blue-500 text-blue-400'
                    : 'border-transparent text-zinc-400 hover:text-zinc-200'
                }`}
              >
                {t.label}
              </button>
            ))}
          </nav>

          {(selectedReport === 'income-statement' ||
            selectedReport === 'general-ledger' ||
            selectedReport === 'trial-balance' ||
            selectedReport === 'balance-sheet') && (
            <div className="flex items-center gap-2 pb-2">
              {selectedReport !== 'balance-sheet' && (
                <input
                  type="date"
                  value={fromDate}
                  onChange={(e) => setFromDate(e.target.value)}
                  aria-label="Från datum"
                  className="bg-zinc-800 border border-zinc-700 rounded-lg px-2.5 py-1 text-xs text-zinc-200 [color-scheme:dark]"
                />
              )}
              <input
                type="date"
                value={toDate}
                onChange={(e) => setToDate(e.target.value)}
                aria-label="Till datum"
                className="bg-zinc-800 border border-zinc-700 rounded-lg px-2.5 py-1 text-xs text-zinc-200 [color-scheme:dark]"
              />
              {(fromDate || toDate) && (
                <button
                  onClick={() => {
                    setFromDate('');
                    setToDate('');
                  }}
                  className="text-xs text-zinc-400 hover:text-white px-2"
                >
                  Rensa
                </button>
              )}
            </div>
          )}
        </div>

        <div className="p-6">
          {/* 1. RESULTATRÄKNING */}
          {selectedReport === 'income-statement' && (
            isLoadingInc ? (
              <div className="py-12 text-center text-zinc-500 text-sm">Laddar resultaträkning...</div>
            ) : incomeStatement ? (
              <div className="space-y-6">
                {incomeStatement.groups
                  .filter((g) => g.accounts.length > 0)
                  .map((g) => (
                    <div key={g.code}>
                      <h3 className="text-sm font-bold text-zinc-200 mb-2 flex items-center justify-between border-b border-zinc-800 pb-2">
                        <span>
                          {g.title}{' '}
                          <span className="text-xs font-mono text-zinc-500">({g.code})</span>
                        </span>
                        <span className="font-mono text-zinc-300">{formatSEK(g.subtotal)}</span>
                      </h3>
                      <table className="w-full text-sm">
                        <tbody className="divide-y divide-zinc-800/50">
                          {g.accounts.map((a) => (
                            <tr
                              key={a.accountId}
                              onClick={() => {
                                setSelectedAccountId(a.accountId);
                                setSelectedReport('general-ledger');
                              }}
                              className="hover:bg-zinc-800/30 cursor-pointer"
                            >
                              <td className="py-2 w-20 font-mono text-blue-400 text-xs">
                                {a.accountNumber}
                              </td>
                              <td className="py-2 text-zinc-300">{a.accountName}</td>
                              <td className="py-2 text-right font-mono text-zinc-200">
                                {formatSEK(a.balance)}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ))}

                <div className="pt-4 border-t-2 border-zinc-700 space-y-2">
                  <div className="flex justify-between text-sm text-zinc-400">
                    <span>Summa intäkter</span>
                    <span className="font-mono text-zinc-200">
                      {formatSEK(incomeStatement.totalRevenue)}
                    </span>
                  </div>
                  <div className="flex justify-between text-sm text-zinc-400">
                    <span>Summa kostnader</span>
                    <span className="font-mono text-zinc-200">
                      {formatSEK(incomeStatement.totalExpenses)}
                    </span>
                  </div>
                  <div className="flex justify-between items-center pt-2 text-lg font-bold">
                    <span className="text-white">Beräknat resultat</span>
                    <span
                      className={`font-mono ${
                        incomeStatement.netIncome >= 0 ? 'text-emerald-400' : 'text-rose-400'
                      }`}
                    >
                      {formatSEK(incomeStatement.netIncome)}
                    </span>
                  </div>
                </div>
              </div>
            ) : null
          )}

          {/* 2. BALANSRÄKNING */}
          {selectedReport === 'balance-sheet' && (
            isLoadingBs ? (
              <div className="py-12 text-center text-zinc-500 text-sm">Laddar balansräkning...</div>
            ) : balanceSheet ? (
              <div className="space-y-6">
                <div
                  className={`flex items-center gap-2 px-4 py-2.5 rounded-xl border text-xs font-medium ${
                    balanceSheet.isBalanced
                      ? 'bg-emerald-500/10 border-emerald-500/20 text-emerald-400'
                      : 'bg-amber-500/10 border-amber-500/20 text-amber-400'
                  }`}
                >
                  {balanceSheet.isBalanced ? (
                    <>
                      <CheckCircle2 size={15} /> Balansräkningen stämmer (Tillgångar = Eget kapital
                      & Skulder)
                    </>
                  ) : (
                    <>
                      <AlertTriangle size={15} /> Differens:{' '}
                      {formatSEK(
                        balanceSheet.totalAssets - balanceSheet.totalEquityAndLiabilities,
                      )}{' '}
                      — kontrollera ingående balanser (#IB)
                    </>
                  )}
                </div>

                <div className="grid grid-cols-1 lg:grid-cols-2 gap-8">
                  {/* Assets */}
                  <div>
                    <h3 className="text-base font-bold text-white mb-3 pb-2 border-b border-zinc-800">
                      Tillgångar (1xxx)
                    </h3>
                    <table className="w-full text-sm">
                      <tbody className="divide-y divide-zinc-800/50">
                        {balanceSheet.assets.map((a) => (
                          <tr
                            key={a.accountId}
                            onClick={() => {
                              setSelectedAccountId(a.accountId);
                              setSelectedReport('general-ledger');
                            }}
                            className="hover:bg-zinc-800/30 cursor-pointer"
                          >
                            <td className="py-2 w-16 font-mono text-blue-400 text-xs">
                              {a.accountNumber}
                            </td>
                            <td className="py-2 text-zinc-300">{a.accountName}</td>
                            <td className="py-2 text-right font-mono text-zinc-200">
                              {formatSEK(a.balance)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                      <tfoot>
                        <tr className="border-t-2 border-zinc-700 font-bold text-white">
                          <td colSpan={2} className="py-3">
                            Summa tillgångar
                          </td>
                          <td className="py-3 text-right font-mono">
                            {formatSEK(balanceSheet.totalAssets)}
                          </td>
                        </tr>
                      </tfoot>
                    </table>
                  </div>

                  {/* Equity & Liabilities */}
                  <div className="space-y-6">
                    <div>
                      <h3 className="text-base font-bold text-white mb-3 pb-2 border-b border-zinc-800">
                        Eget kapital (20xx)
                      </h3>
                      <table className="w-full text-sm">
                        <tbody className="divide-y divide-zinc-800/50">
                          {balanceSheet.equity.map((a) => (
                            <tr
                              key={a.accountId}
                              onClick={() => {
                                setSelectedAccountId(a.accountId);
                                setSelectedReport('general-ledger');
                              }}
                              className="hover:bg-zinc-800/30 cursor-pointer"
                            >
                              <td className="py-2 w-16 font-mono text-purple-400 text-xs">
                                {a.accountNumber}
                              </td>
                              <td className="py-2 text-zinc-300">{a.accountName}</td>
                              <td className="py-2 text-right font-mono text-zinc-200">
                                {formatSEK(a.balance)}
                              </td>
                            </tr>
                          ))}
                          <tr className="bg-zinc-800/30">
                            <td className="py-2 w-16 font-mono text-emerald-400 text-xs">—</td>
                            <td className="py-2 text-zinc-200 font-medium">
                              Beräknat resultat (3xxx–8xxx)
                            </td>
                            <td className="py-2 text-right font-mono text-emerald-400 font-medium">
                              {formatSEK(balanceSheet.calculatedResult)}
                            </td>
                          </tr>
                        </tbody>
                      </table>
                    </div>

                    <div>
                      <h3 className="text-base font-bold text-white mb-3 pb-2 border-b border-zinc-800">
                        Skulder (21xx–29xx)
                      </h3>
                      <table className="w-full text-sm">
                        <tbody className="divide-y divide-zinc-800/50">
                          {balanceSheet.liabilities.map((a) => (
                            <tr
                              key={a.accountId}
                              onClick={() => {
                                setSelectedAccountId(a.accountId);
                                setSelectedReport('general-ledger');
                              }}
                              className="hover:bg-zinc-800/30 cursor-pointer"
                            >
                              <td className="py-2 w-16 font-mono text-rose-400 text-xs">
                                {a.accountNumber}
                              </td>
                              <td className="py-2 text-zinc-300">{a.accountName}</td>
                              <td className="py-2 text-right font-mono text-zinc-200">
                                {formatSEK(a.balance)}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                        <tfoot>
                          <tr className="border-t-2 border-zinc-700 font-bold text-white">
                            <td colSpan={2} className="py-3">
                              Summa eget kapital och skulder
                            </td>
                            <td className="py-3 text-right font-mono">
                              {formatSEK(balanceSheet.totalEquityAndLiabilities)}
                            </td>
                          </tr>
                        </tfoot>
                      </table>
                    </div>
                  </div>
                </div>
              </div>
            ) : null
          )}

          {/* 3. HUVUDBOK */}
          {selectedReport === 'general-ledger' && (
            <div className="space-y-5">
              <div className="flex flex-wrap items-center gap-3 no-print">
                <label className="text-xs font-semibold text-zinc-400 uppercase">Konto:</label>
                <select
                  value={effectiveAccountId}
                  onChange={(e) => setSelectedAccountId(Number(e.target.value))}
                  className="bg-zinc-800 border border-zinc-700 rounded-xl px-3.5 py-2 text-sm text-white min-w-[280px]"
                >
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.accountNumber} — {a.name}
                    </option>
                  ))}
                </select>
              </div>

              {isLoadingLedger ? (
                <div className="py-12 text-center text-zinc-500 text-sm">Laddar huvudbok...</div>
              ) : ledger ? (
                <div className="space-y-4">
                  <div className="flex flex-wrap items-center justify-between gap-3 p-4 rounded-xl bg-zinc-950/60 border border-zinc-800">
                    <div>
                      <span className="font-mono text-blue-400 font-bold mr-2">
                        {ledger.accountNumber}
                      </span>
                      <span className="font-semibold text-white">{ledger.accountName}</span>
                    </div>
                    <div className="flex items-center gap-6 text-xs">
                      <div>
                        <span className="text-zinc-500">IB: </span>
                        <span className="font-mono text-zinc-200">
                          {formatSEK(ledger.openingBalance)}
                        </span>
                      </div>
                      <div>
                        <span className="text-zinc-500">UB: </span>
                        <span className="font-mono font-bold text-white">
                          {formatSEK(ledger.closingBalance)}
                        </span>
                      </div>
                    </div>
                  </div>

                  <div className="overflow-x-auto">
                    <table className="w-full text-sm">
                      <thead className="border-b border-zinc-800 text-[11px] uppercase text-zinc-500">
                        <tr>
                          <th className="py-2.5 text-left w-28">Datum</th>
                          <th className="py-2.5 text-left w-20">Ver.nr</th>
                          <th className="py-2.5 text-left">Beskrivning</th>
                          <th className="py-2.5 text-right w-28">Debet</th>
                          <th className="py-2.5 text-right w-28">Kredit</th>
                          <th className="py-2.5 text-right w-32">Saldo</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-zinc-800/50">
                        <tr className="bg-zinc-800/20 text-zinc-400 text-xs">
                          <td colSpan={5} className="py-2 font-medium">
                            Ingående balans (IB)
                          </td>
                          <td className="py-2 text-right font-mono">
                            {formatSEK(ledger.openingBalance)}
                          </td>
                        </tr>
                        {ledger.entries.map((e, idx) => (
                          <tr key={`${e.verifierId}-${idx}`} className="hover:bg-zinc-800/30">
                            <td className="py-2 font-mono text-xs text-zinc-400">
                              {e.transactionDate}
                            </td>
                            <td className="py-2 font-mono text-blue-400 font-semibold text-xs">
                              {e.verifierRef}
                            </td>
                            <td className="py-2 text-zinc-200">{e.description}</td>
                            <td className="py-2 text-right font-mono text-zinc-200">
                              {e.debit > 0 ? formatSEK(e.debit) : ''}
                            </td>
                            <td className="py-2 text-right font-mono text-zinc-200">
                              {e.credit > 0 ? formatSEK(e.credit) : ''}
                            </td>
                            <td className="py-2 text-right font-mono text-zinc-100 font-medium">
                              {formatSEK(e.runningBalance)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                      <tfoot className="border-t-2 border-zinc-700 font-bold text-white">
                        <tr>
                          <td colSpan={3} className="py-3">
                            Summa / Utgående balans (UB)
                          </td>
                          <td className="py-3 text-right font-mono">
                            {formatSEK(ledger.totalDebit)}
                          </td>
                          <td className="py-3 text-right font-mono">
                            {formatSEK(ledger.totalCredit)}
                          </td>
                          <td className="py-3 text-right font-mono text-blue-400">
                            {formatSEK(ledger.closingBalance)}
                          </td>
                        </tr>
                      </tfoot>
                    </table>
                  </div>
                </div>
              ) : null}
            </div>
          )}

          {/* 4. RÅBALANS */}
          {selectedReport === 'trial-balance' && (
            isLoadingTb ? (
              <div className="py-12 text-center text-zinc-500 text-sm">Laddar råbalans...</div>
            ) : trialBalance ? (
              <div className="overflow-x-auto">
                <table className="w-full text-sm">
                  <thead className="border-b border-zinc-800 text-[11px] uppercase text-zinc-500">
                    <tr>
                      <th className="py-2.5 text-left w-20">Konto</th>
                      <th className="py-2.5 text-left">Kontonamn</th>
                      <th className="py-2.5 text-right w-28">IB</th>
                      <th className="py-2.5 text-right w-28">Debet</th>
                      <th className="py-2.5 text-right w-28">Kredit</th>
                      <th className="py-2.5 text-right w-28">Förändring</th>
                      <th className="py-2.5 text-right w-32">UB</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-zinc-800/50">
                    {trialBalance.rows.map((r) => (
                      <tr
                        key={r.accountId}
                        onClick={() => {
                          setSelectedAccountId(r.accountId);
                          setSelectedReport('general-ledger');
                        }}
                        className="hover:bg-zinc-800/30 cursor-pointer"
                      >
                        <td className="py-2 font-mono text-blue-400 text-xs">{r.accountNumber}</td>
                        <td className="py-2 text-zinc-200">{r.accountName}</td>
                        <td className="py-2 text-right font-mono text-zinc-400">
                          {formatSEK(r.openingBalance)}
                        </td>
                        <td className="py-2 text-right font-mono text-zinc-300">
                          {formatSEK(r.periodDebit)}
                        </td>
                        <td className="py-2 text-right font-mono text-zinc-300">
                          {formatSEK(r.periodCredit)}
                        </td>
                        <td className="py-2 text-right font-mono text-zinc-300">
                          {formatSEK(r.periodChange)}
                        </td>
                        <td className="py-2 text-right font-mono text-white font-medium">
                          {formatSEK(r.closingBalance)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                  <tfoot className="border-t-2 border-zinc-700 font-bold text-white">
                    <tr>
                      <td colSpan={2} className="py-3">
                        Totalt ({trialBalance.rows.length} konton)
                      </td>
                      <td className="py-3 text-right font-mono">
                        {formatSEK(trialBalance.totalOpeningBalance)}
                      </td>
                      <td className="py-3 text-right font-mono">
                        {formatSEK(trialBalance.totalDebit)}
                      </td>
                      <td className="py-3 text-right font-mono">
                        {formatSEK(trialBalance.totalCredit)}
                      </td>
                      <td className="py-3 text-right font-mono">—</td>
                      <td className="py-3 text-right font-mono">
                        {formatSEK(trialBalance.totalClosingBalance)}
                      </td>
                    </tr>
                  </tfoot>
                </table>
              </div>
            ) : null
          )}

          {/* 5. MOMSRAPPORT */}
          {selectedReport === 'vat' && (
            <div className="space-y-6 max-w-3xl">
              <div className="flex flex-wrap items-center gap-2 no-print">
                {[
                  { id: 'year', label: `Helår ${fyYear}` },
                  { id: 'Q1', label: 'Q1 (Jan–Mar)' },
                  { id: 'Q2', label: 'Q2 (Apr–Jun)' },
                  { id: 'Q3', label: 'Q3 (Jul–Sep)' },
                  { id: 'Q4', label: 'Q4 (Okt–Dec)' },
                  { id: 'custom', label: 'Valfri period' },
                ].map((p) => (
                  <button
                    key={p.id}
                    onClick={() => setVatPreset(p.id)}
                    className={`px-3 py-1.5 rounded-lg text-xs font-medium border transition-colors ${
                      vatPreset === p.id
                        ? 'bg-blue-600 text-white border-blue-600'
                        : 'bg-zinc-800 text-zinc-400 border-zinc-700 hover:text-white'
                    }`}
                  >
                    {p.label}
                  </button>
                ))}
              </div>

              {vatPreset === 'custom' && (
                <div className="flex items-center gap-3 no-print">
                  <input
                    type="date"
                    value={fromDate}
                    onChange={(e) => setFromDate(e.target.value)}
                    className="bg-zinc-800 border border-zinc-700 rounded-lg px-3 py-1.5 text-xs text-white [color-scheme:dark]"
                  />
                  <span className="text-zinc-500 text-xs">till</span>
                  <input
                    type="date"
                    value={toDate}
                    onChange={(e) => setToDate(e.target.value)}
                    className="bg-zinc-800 border border-zinc-700 rounded-lg px-3 py-1.5 text-xs text-white [color-scheme:dark]"
                  />
                </div>
              )}

              {isLoadingVat ? (
                <div className="py-12 text-center text-zinc-500 text-sm">Laddar momsrapport...</div>
              ) : vatReport ? (
                <div className="space-y-5">
                  <table className="w-full text-sm">
                    <tbody className="divide-y divide-zinc-800">
                      <tr>
                        <td className="py-3 font-mono text-xs text-zinc-500 w-20">Ruta 05</td>
                        <td className="py-3 text-zinc-200">
                          Momspliktig försäljning som inte ingår i annan ruta (3000–3043)
                        </td>
                        <td className="py-3 text-right font-mono text-zinc-100">
                          {formatSEK(vatReport.totalSalesBase)}
                        </td>
                      </tr>
                      <tr>
                        <td className="py-3 font-mono text-xs text-zinc-500">Ruta 10</td>
                        <td className="py-3 text-zinc-200">Utgående moms 25% (2610–2613, 2616–2619)</td>
                        <td className="py-3 text-right font-mono text-zinc-100">
                          {formatSEK(vatReport.outgoingVat25)}
                        </td>
                      </tr>
                      <tr>
                        <td className="py-3 font-mono text-xs text-zinc-500">Ruta 11</td>
                        <td className="py-3 text-zinc-200">Utgående moms 12% (2620–2629)</td>
                        <td className="py-3 text-right font-mono text-zinc-100">
                          {formatSEK(vatReport.outgoingVat12)}
                        </td>
                      </tr>
                      <tr>
                        <td className="py-3 font-mono text-xs text-zinc-500">Ruta 12</td>
                        <td className="py-3 text-zinc-200">Utgående moms 6% (2630–2639)</td>
                        <td className="py-3 text-right font-mono text-zinc-100">
                          {formatSEK(vatReport.outgoingVat6)}
                        </td>
                      </tr>
                      {vatReport.euGoodsPurchases > 0 && (
                        <tr>
                          <td className="py-3 font-mono text-xs text-indigo-400">Ruta 20</td>
                          <td className="py-3 text-zinc-200">
                            Inköp av varor från annat EU-land (4515–4519)
                          </td>
                          <td className="py-3 text-right font-mono text-zinc-100">
                            {formatSEK(vatReport.euGoodsPurchases)}
                          </td>
                        </tr>
                      )}
                      <tr>
                        <td className="py-3 font-mono text-xs text-indigo-400">Ruta 21</td>
                        <td className="py-3 text-zinc-200">
                          Inköp av tjänster från annat EU-land enligt huvudregeln (4531–4538)
                        </td>
                        <td className="py-3 text-right font-mono text-zinc-100">
                          {formatSEK(vatReport.euServicesPurchases)}
                        </td>
                      </tr>
                      <tr>
                        <td className="py-3 font-mono text-xs text-indigo-400">Ruta 30</td>
                        <td className="py-3 text-zinc-200">
                          Utgående moms 25% på inköp i ruta 20–24 (omvänd skattskyldighet 2614–2615)
                        </td>
                        <td className="py-3 text-right font-mono text-zinc-100">
                          {formatSEK(vatReport.euReverseChargeVat25)}
                        </td>
                      </tr>
                      <tr className="bg-zinc-800/30 font-semibold">
                        <td className="py-3" />
                        <td className="py-3 text-zinc-100">Summa utgående moms</td>
                        <td className="py-3 text-right font-mono text-white">
                          {formatSEK(vatReport.totalOutgoingVat)}
                        </td>
                      </tr>
                      <tr>
                        <td className="py-3 font-mono text-xs text-zinc-500">Ruta 48</td>
                        <td className="py-3 text-zinc-200">Ingående moms att dra av (2640–2649)</td>
                        <td className="py-3 text-right font-mono text-zinc-100">
                          {formatSEK(vatReport.incomingVat)}
                        </td>
                      </tr>
                      <tr className="bg-blue-500/10 border-t-2 border-blue-500/30 font-bold text-base">
                        <td className="py-4 px-2 font-mono text-xs text-blue-400">Ruta 49</td>
                        <td className="py-4 text-white">
                          {vatReport.netVat >= 0
                            ? 'Moms att betala till Skatteverket'
                            : 'Moms att få tillbaka från Skatteverket'}
                        </td>
                        <td
                          className={`py-4 px-2 text-right font-mono ${
                            vatReport.netVat >= 0 ? 'text-amber-400' : 'text-emerald-400'
                          }`}
                        >
                          {formatSEK(Math.abs(vatReport.netVat))}
                        </td>
                      </tr>
                    </tbody>
                  </table>

                  <div className="flex flex-wrap items-center gap-3 pt-2 no-print">
                    <a
                      href={vatEskdDownloadUrl(fyId, vatRange.from, vatRange.to)}
                      className="inline-flex items-center gap-2 px-4 py-2.5 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-xs font-semibold transition-colors"
                    >
                      <FileCode2 size={15} />
                      Ladda ner Skatteverket eSKD (.xml)
                    </a>

                    {activeFy && !activeFy.isClosed && (
                      <button
                        type="button"
                        disabled={vatSettlementMutation.isPending}
                        onClick={() => {
                          if (
                            confirm(
                              'Bokföra momsredovisning (nollställer 2610–2649 mot 2650 Redovisningskonto för moms)?',
                            )
                          ) {
                            setVatBookedNotice(null);
                            vatSettlementMutation.mutate();
                          }
                        }}
                        className="inline-flex items-center gap-2 px-4 py-2.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded-xl text-xs font-semibold transition-colors"
                      >
                        <Sparkles size={15} />
                        {vatSettlementMutation.isPending
                          ? 'Bokför...'
                          : 'Bokför momsredovisning (→ 2650)'}
                      </button>
                    )}
                  </div>

                  {vatBookedNotice && (
                    <div className="bg-emerald-500/10 border border-emerald-500/20 text-emerald-300 rounded-xl px-4 py-3 text-xs flex items-center gap-2">
                      <CheckCircle2 size={15} /> {vatBookedNotice}
                    </div>
                  )}

                  {vatSettlementMutation.isError && (
                    <div className="bg-red-500/10 border border-red-500/20 text-red-300 rounded-xl px-4 py-3 text-xs">
                      {String(vatSettlementMutation.error)}
                    </div>
                  )}

                  <div className="p-4 rounded-xl bg-zinc-950/60 border border-zinc-800 text-xs text-zinc-400">
                    Tips: Ladda upp <code className="text-blue-400">momsdeklaration_*.xml</code>{' '}
                    direkt på <strong>skatteverket.se → Momsdeklaration → Ladda upp fil</strong>{' '}
                    (eSKD-formatet avrundar automatiskt till hela kronor).
                  </div>
                </div>
              ) : null}
            </div>
          )}

          {/* 6. NE-BILAGA (K1) */}
          {selectedReport === 'ne-bilaga' && (
            isLoadingNe ? (
              <div className="py-12 text-center text-zinc-500 text-sm">Laddar NE-bilaga...</div>
            ) : neBilaga ? (
              <div className="space-y-8">
                <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 p-4 rounded-xl bg-blue-500/10 border border-blue-500/20">
                  <div className="text-xs text-blue-200 space-y-1">
                    <div>
                      Underlag för <strong>NE-bilagan (SKV 2161 — Förenklat årsbokslut K1)</strong>{' '}
                      vid inkomstdeklaration för enskild näringsverksamhet.
                    </div>
                    <div className="text-blue-300/80">
                      Ladda ner både <code className="text-blue-200">INFO.SRU</code> och{' '}
                      <code className="text-blue-200">BLANKETTER.SRU</code> och ladda upp dem
                      tillsammans under <strong>skatteverket.se → Filöverföring</strong>.
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-2 shrink-0 no-print">
                    <a
                      href={neSruInfoDownloadUrl(fyId)}
                      className="inline-flex items-center gap-1.5 px-3.5 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-xs font-semibold transition-colors"
                    >
                      <FileCode2 size={14} /> INFO.SRU
                    </a>
                    <a
                      href={neSruBlanketterDownloadUrl(fyId)}
                      className="inline-flex items-center gap-1.5 px-3.5 py-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl text-xs font-semibold transition-colors"
                    >
                      <FileCode2 size={14} /> BLANKETTER.SRU
                    </a>
                  </div>
                </div>

                <div className="grid grid-cols-1 lg:grid-cols-2 gap-8">
                  <div>
                    <h3 className="text-base font-bold text-white mb-3 pb-2 border-b border-zinc-800">
                      Balansräkning (B1–B16)
                    </h3>
                    <table className="w-full text-sm">
                      <tbody className="divide-y divide-zinc-800/50">
                        {neBilaga.balanceLines.map((l) => (
                          <tr key={l.boxCode}>
                            <td className="py-2 font-mono text-xs text-blue-400 w-24 whitespace-nowrap">
                              {l.boxCode}{' '}
                              <span className="text-zinc-600 text-[10px]">({l.sruCode})</span>
                            </td>
                            <td className="py-2 text-zinc-300">{l.label}</td>
                            <td className="py-2 text-right font-mono text-zinc-100">
                              {formatSEK(l.amount, 0)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>

                  <div>
                    <h3 className="text-base font-bold text-white mb-3 pb-2 border-b border-zinc-800">
                      Resultaträkning (R1–R11)
                    </h3>
                    <table className="w-full text-sm">
                      <tbody className="divide-y divide-zinc-800/50">
                        {neBilaga.incomeLines.map((l) => (
                          <tr
                            key={l.boxCode}
                            className={l.boxCode === 'R11' ? 'bg-zinc-800/40 font-bold' : ''}
                          >
                            <td className="py-2.5 font-mono text-xs text-emerald-400 w-24 whitespace-nowrap">
                              {l.boxCode}{' '}
                              <span className="text-zinc-600 text-[10px]">({l.sruCode})</span>
                            </td>
                            <td className="py-2.5 text-zinc-200">{l.label}</td>
                            <td className="py-2.5 text-right font-mono text-white">
                              {formatSEK(l.amount, 0)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              </div>
            ) : null
          )}
        </div>
      </div>
    </div>
  );
}
