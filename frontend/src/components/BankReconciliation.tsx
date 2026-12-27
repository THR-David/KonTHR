import { useRef, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  clearBankTransactions,
  getActiveFiscalYear,
  getBankOverview,
  importBankCsv,
  setBankIgnored,
} from '../api/client';
import type { BankImportSummary, BankTransactionView } from '../types/models';
import CreateVerifierModal from './CreateVerifierModal';
import { formatSEK } from '../utils/templates';
import {
  Landmark,
  Upload,
  CheckCircle2,
  Clock,
  EyeOff,
  Trash2,
  ArrowRight,
  AlertCircle,
} from 'lucide-react';

export default function BankReconciliation() {
  const queryClient = useQueryClient();
  const fileRef = useRef<HTMLInputElement>(null);
  const [filter, setFilter] = useState<'unmatched' | 'all'>('unmatched');
  const [importInfo, setImportInfo] = useState<BankImportSummary | null>(null);
  const [bookingRow, setBookingRow] = useState<BankTransactionView | null>(null);

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const { data: overview, isLoading } = useQuery({
    queryKey: ['bankOverview', activeFy?.id],
    queryFn: () => getBankOverview(activeFy?.id),
  });

  const importMutation = useMutation({
    mutationFn: importBankCsv,
    onSuccess: (summary) => {
      setImportInfo(summary);
      queryClient.invalidateQueries({ queryKey: ['bankOverview'] });
    },
  });

  const ignoreMutation = useMutation({
    mutationFn: ({ id, ignored }: { id: number; ignored: boolean }) =>
      setBankIgnored(id, ignored),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['bankOverview'] }),
  });

  const clearMutation = useMutation({
    mutationFn: clearBankTransactions,
    onSuccess: () => {
      setImportInfo(null);
      queryClient.invalidateQueries({ queryKey: ['bankOverview'] });
    },
  });

  const rows = (overview?.transactions ?? []).filter((r) => {
    if (filter === 'unmatched') return !r.matchedVerifier && !r.ignored;
    return true;
  });

  const diff =
    overview?.latestBankBalance != null
      ? overview.latestBankBalance - overview.ledger1930Balance
      : null;

  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div className="flex items-center gap-3">
          <div className="p-2.5 bg-zinc-900 rounded-xl text-blue-400 border border-zinc-800">
            <Landmark size={20} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-white">Bankavstämning (CSV)</h1>
            <p className="text-xs text-zinc-400">
              Valfri import av kontoutdrag från Swedbank, Handelsbanken, SEB, Nordea, LF m.fl. —
              hittar obokförda bankhändelser automatiskt
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2.5">
          <input
            ref={fileRef}
            type="file"
            accept=".csv,.txt"
            className="hidden"
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) importMutation.mutate(f);
              e.target.value = '';
            }}
          />
          <button
            onClick={() => fileRef.current?.click()}
            disabled={importMutation.isPending}
            className="flex items-center gap-2 px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold"
          >
            <Upload size={15} />
            {importMutation.isPending ? 'Importerar...' : 'Importera bank-CSV'}
          </button>

          {(overview?.transactions.length ?? 0) > 0 && (
            <button
              onClick={() => {
                if (confirm('Rensa alla importerade bankrader? (Påverkar INTE dina bokförda verifikat)')) {
                  clearMutation.mutate();
                }
              }}
              className="p-2 bg-zinc-800 hover:bg-zinc-700 text-zinc-400 hover:text-red-400 border border-zinc-700 rounded-xl"
              title="Rensa importerade bankrader"
            >
              <Trash2 size={16} />
            </button>
          )}
        </div>
      </div>

      {/* Balance Comparison Cards */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">
            Bokfört saldo (Konto 1930)
          </div>
          <div className="text-2xl font-bold font-mono text-white mt-1">
            {formatSEK(overview?.ledger1930Balance ?? 0)}
          </div>
        </div>

        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">
            Senaste banksaldo (CSV)
          </div>
          <div className="text-2xl font-bold font-mono text-white mt-1">
            {overview?.latestBankBalance != null ? formatSEK(overview.latestBankBalance) : '—'}
          </div>
          {diff != null && (
            <div
              className={`text-xs mt-1 font-mono ${
                Math.abs(diff) < 0.01 ? 'text-emerald-400' : 'text-amber-400'
              }`}
            >
              {Math.abs(diff) < 0.01
                ? 'Stämmer exakt mot bokföringen!'
                : `Differens: ${formatSEK(diff)}`}
            </div>
          )}
        </div>

        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">Obokförda bankrader</div>
          <div
            className={`text-2xl font-bold font-mono mt-1 ${
              (overview?.unmatchedCount ?? 0) > 0 ? 'text-amber-400' : 'text-emerald-400'
            }`}
          >
            {overview?.unmatchedCount ?? 0} st
          </div>
        </div>
      </div>

      {importInfo && (
        <div className="bg-emerald-500/10 border border-emerald-500/20 text-emerald-300 rounded-xl px-4 py-3 text-xs flex items-center gap-2">
          <CheckCircle2 size={15} />
          Importerade <strong>{importInfo.imported}</strong> nya bankrader (
          {importInfo.duplicatesSkipped} redan importerade hoppades över).
        </div>
      )}

      {importMutation.isError && (
        <div className="bg-red-500/10 border border-red-500/20 text-red-300 rounded-xl px-4 py-3 text-xs flex items-center gap-2">
          <AlertCircle size={15} /> {String(importMutation.error)}
        </div>
      )}

      {/* Filter Bar */}
      <div className="flex items-center justify-between">
        <div className="inline-flex bg-zinc-900 border border-zinc-800 rounded-xl p-1">
          <button
            onClick={() => setFilter('unmatched')}
            className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold ${
              filter === 'unmatched' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
            }`}
          >
            Obokförda ({overview?.unmatchedCount ?? 0})
          </button>
          <button
            onClick={() => setFilter('all')}
            className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold ${
              filter === 'all' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
            }`}
          >
            Alla rader ({overview?.transactions.length ?? 0})
          </button>
        </div>
      </div>

      {/* Table */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
        {isLoading ? (
          <div className="p-10 text-center text-zinc-500 text-sm">Laddar bankrader...</div>
        ) : rows.length === 0 ? (
          <div className="p-12 text-center space-y-2">
            <Landmark size={30} className="mx-auto text-zinc-600" />
            <div className="text-sm font-semibold text-white">
              {overview?.transactions.length
                ? 'Alla bankrader är avstämda!'
                : 'Ingen bank-CSV importerad ännu'}
            </div>
            <p className="text-xs text-zinc-500 max-w-md mx-auto">
              Ladda ner en CSV-fil från din internetbank och importera den här för att snabbt
              stämma av och bokföra saknade transaktioner.
            </p>
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left">
              <thead className="bg-zinc-800/40 border-b border-zinc-800 text-[11px] uppercase text-zinc-400">
                <tr>
                  <th className="px-5 py-3 w-28">Datum</th>
                  <th className="px-4 py-3">Banktext</th>
                  <th className="px-4 py-3 text-right w-32">Belopp</th>
                  <th className="px-4 py-3 w-36">Status</th>
                  <th className="px-5 py-3 text-right w-44">Åtgärd</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-800/60 text-sm">
                {rows.map((r) => (
                  <tr key={r.id} className="hover:bg-zinc-800/30">
                    <td className="px-5 py-3 font-mono text-xs text-zinc-400">{r.bookingDate}</td>
                    <td className="px-4 py-3 text-zinc-200">
                      <div>{r.description}</div>
                      {r.reference && (
                        <div className="text-[11px] text-zinc-500 font-mono">{r.reference}</div>
                      )}
                    </td>
                    <td
                      className={`px-4 py-3 text-right font-mono font-medium ${
                        r.amount >= 0 ? 'text-emerald-400' : 'text-zinc-200'
                      }`}
                    >
                      {formatSEK(r.amount)}
                    </td>
                    <td className="px-4 py-3">
                      {r.matchedVerifier ? (
                        <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium bg-emerald-500/15 text-emerald-400 border border-emerald-500/20">
                          <CheckCircle2 size={12} /> {r.matchedVerifier.series}
                          {r.matchedVerifier.number}
                        </span>
                      ) : r.ignored ? (
                        <span className="text-xs text-zinc-500">Ignorerad</span>
                      ) : (
                        <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium bg-amber-500/15 text-amber-400 border border-amber-500/20">
                          <Clock size={12} /> Obokförd
                        </span>
                      )}
                    </td>
                    <td className="px-5 py-3 text-right whitespace-nowrap space-x-2">
                      {!r.matchedVerifier && !r.ignored && (
                        <>
                          <button
                            onClick={() => setBookingRow(r)}
                            className="inline-flex items-center gap-1 px-3 py-1.5 bg-blue-600 hover:bg-blue-500 text-white rounded-lg text-xs font-semibold"
                          >
                            Bokför <ArrowRight size={12} />
                          </button>
                          <button
                            onClick={() => ignoreMutation.mutate({ id: r.id, ignored: true })}
                            title="Ignorera rad"
                            className="p-1.5 text-zinc-500 hover:text-zinc-200"
                          >
                            <EyeOff size={14} />
                          </button>
                        </>
                      )}
                      {r.ignored && (
                        <button
                          onClick={() => ignoreMutation.mutate({ id: r.id, ignored: false })}
                          className="text-xs text-zinc-400 hover:text-white"
                        >
                          Återställ
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <CreateVerifierModal
        isOpen={!!bookingRow}
        onClose={() => {
          setBookingRow(null);
          queryClient.invalidateQueries({ queryKey: ['bankOverview'] });
        }}
        initialBankRow={bookingRow}
      />
    </div>
  );
}
