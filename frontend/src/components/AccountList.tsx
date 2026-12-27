import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  deleteOpeningBalance,
  getAccountBalances,
  getAccounts,
  getActiveFiscalYear,
  getOpeningBalances,
  upsertOpeningBalance,
} from '../api/client';
import { AccountType } from '../types/models';
import CreateAccountModal from './CreateAccountModal';
import { formatSEK } from '../utils/templates';
import { Search, Plus, Briefcase, BookOpen, Trash2, Scale } from 'lucide-react';

interface AccountListProps {
  onOpenLedger?: (accountId: number) => void;
}

export default function AccountList({ onOpenLedger }: AccountListProps) {
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<'accounts' | 'ib'>('accounts');
  const [isCreateModalOpen, setIsCreateModalOpen] = useState(false);
  const [selectedType, setSelectedType] = useState<AccountType | undefined>(undefined);
  const [searchQuery, setSearchQuery] = useState('');
  const [onlyNonZero, setOnlyNonZero] = useState(false);

  // Opening balance form state
  const [ibAccountId, setIbAccountId] = useState<number>(0);
  const [ibAmount, setIbAmount] = useState('');

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const { data: accounts = [], isLoading } = useQuery({
    queryKey: ['accounts'],
    queryFn: () => getAccounts(false),
  });

  const { data: balances = {} } = useQuery({
    queryKey: ['accountBalances', activeFy?.id],
    queryFn: () => getAccountBalances(activeFy?.id),
    enabled: activeFy !== undefined,
  });

  const { data: openingBalances = [] } = useQuery({
    queryKey: ['openingBalances', activeFy?.id],
    queryFn: () => getOpeningBalances(activeFy!.id),
    enabled: !!activeFy?.id && tab === 'ib',
  });

  const upsertIbMutation = useMutation({
    mutationFn: upsertOpeningBalance,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['openingBalances'] });
      queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
      queryClient.invalidateQueries({ queryKey: ['accountBalances'] });
      setIbAccountId(0);
      setIbAmount('');
    },
  });

  const deleteIbMutation = useMutation({
    mutationFn: deleteOpeningBalance,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['openingBalances'] });
      queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
      queryClient.invalidateQueries({ queryKey: ['accountBalances'] });
    },
  });

  const filteredAccounts = accounts.filter((acc) => {
    if (selectedType && acc.accountType !== selectedType) return false;
    if (onlyNonZero && Math.abs(balances[String(acc.id)] ?? 0) < 0.005) return false;
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase();
      return (
        acc.name.toLowerCase().includes(q) || acc.accountNumber.toString().includes(q)
      );
    }
    return true;
  });

  const getTypeBadge = (type: AccountType) => {
    switch (type) {
      case AccountType.Asset:
        return { label: 'Tillgång', cls: 'text-blue-400 bg-blue-500/10 border-blue-500/20' };
      case AccountType.Equity:
        return { label: 'Eget kapital', cls: 'text-purple-400 bg-purple-500/10 border-purple-500/20' };
      case AccountType.Liability:
        return { label: 'Skuld', cls: 'text-rose-400 bg-rose-500/10 border-rose-500/20' };
      case AccountType.Revenue:
        return { label: 'Intäkt', cls: 'text-emerald-400 bg-emerald-500/10 border-emerald-500/20' };
      default:
        return { label: 'Kostnad', cls: 'text-amber-400 bg-amber-500/10 border-amber-500/20' };
    }
  };

  const ibSum = openingBalances.reduce((sum, ob) => sum + Number(ob.amount), 0);
  const balanceSheetAccounts = accounts.filter((a) => a.accountNumber >= 1000 && a.accountNumber <= 2999);

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div className="flex items-center gap-3">
          <div className="p-2.5 bg-zinc-900 rounded-xl text-blue-400 border border-zinc-800">
            <Briefcase size={20} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-white tracking-tight">Kontoplan (BAS)</h1>
            <p className="text-xs text-zinc-400">
              {accounts.length} aktiva konton · klicka på ett konto för att öppna huvudbok
            </p>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <div className="inline-flex bg-zinc-900 border border-zinc-800 rounded-xl p-1">
            <button
              onClick={() => setTab('accounts')}
              className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                tab === 'accounts' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Kontoplan
            </button>
            <button
              onClick={() => setTab('ib')}
              className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                tab === 'ib' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Ingående balanser (#IB)
            </button>
          </div>

          <button
            onClick={() => setIsCreateModalOpen(true)}
            className="flex items-center gap-2 px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl font-semibold text-sm transition-colors"
          >
            <Plus size={16} />
            Nytt konto
          </button>
        </div>
      </div>

      {tab === 'accounts' ? (
        <>
          {/* Filters */}
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-4 flex flex-col lg:flex-row gap-3 items-stretch lg:items-center justify-between">
            <div className="flex flex-wrap gap-1.5 items-center">
              {[
                { key: undefined, label: 'Alla' },
                { key: AccountType.Asset, label: 'Tillgångar (1xxx)' },
                { key: AccountType.Equity, label: 'Eget kapital (20xx)' },
                { key: AccountType.Liability, label: 'Skulder (21-29xx)' },
                { key: AccountType.Revenue, label: 'Intäkter (3xxx)' },
                { key: AccountType.Expense, label: 'Kostnader (4-8xxx)' },
              ].map((btn) => (
                <button
                  key={btn.label}
                  onClick={() => setSelectedType(btn.key)}
                  className={`px-3 py-1.5 rounded-lg text-xs font-medium border transition-colors ${
                    selectedType === btn.key
                      ? 'bg-zinc-100 text-zinc-950 border-zinc-100'
                      : 'bg-zinc-800/60 text-zinc-400 border-zinc-700 hover:text-white'
                  }`}
                >
                  {btn.label}
                </button>
              ))}

              <label className="ml-2 flex items-center gap-1.5 text-xs text-zinc-400 cursor-pointer">
                <input
                  type="checkbox"
                  checked={onlyNonZero}
                  onChange={(e) => setOnlyNonZero(e.target.checked)}
                  className="rounded bg-zinc-800 border-zinc-700"
                />
                Endast med saldo
              </label>
            </div>

            <div className="relative lg:w-72">
              <Search
                size={15}
                className="absolute left-3 top-1/2 -translate-y-1/2 text-zinc-500"
              />
              <input
                type="text"
                placeholder="Sök kontonummer eller namn..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="w-full bg-zinc-800 border border-zinc-700 rounded-xl pl-9 pr-3 py-2 text-sm text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500"
              />
            </div>
          </div>

          {/* Account Table */}
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
            {isLoading ? (
              <div className="p-10 text-center text-zinc-500 text-sm">Laddar kontoplan...</div>
            ) : filteredAccounts.length === 0 ? (
              <div className="p-10 text-center text-zinc-500 text-sm">Inga konton matchade filtret</div>
            ) : (
              <div className="divide-y divide-zinc-800/60 max-h-[65vh] overflow-y-auto">
                {filteredAccounts.map((acc) => {
                  const badge = getTypeBadge(acc.accountType);
                  const bal = balances[String(acc.id)] ?? 0;
                  return (
                    <div
                      key={acc.id}
                      onClick={() => onOpenLedger?.(acc.id)}
                      className="flex items-center justify-between px-5 py-3 hover:bg-zinc-800/40 transition-colors cursor-pointer"
                    >
                      <div className="flex items-center gap-3.5 min-w-0">
                        <span
                          className={`w-14 py-1 text-center rounded-lg font-mono font-bold text-xs border shrink-0 ${badge.cls}`}
                        >
                          {acc.accountNumber}
                        </span>
                        <div className="min-w-0">
                          <div className="text-sm font-medium text-zinc-100 truncate">
                            {acc.name}
                          </div>
                          <div className="text-[11px] text-zinc-500">{badge.label}</div>
                        </div>
                      </div>

                      <div className="flex items-center gap-4 shrink-0">
                        <span
                          className={`font-mono text-sm ${
                            Math.abs(bal) < 0.005 ? 'text-zinc-600' : 'text-zinc-200 font-medium'
                          }`}
                        >
                          {formatSEK(bal)}
                        </span>
                        <span
                          title="Öppna huvudbok"
                          className="text-zinc-500 hover:text-blue-400"
                        >
                          <BookOpen size={15} />
                        </span>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </>
      ) : (
        /* Opening Balances (#IB) Editor */
        <div className="space-y-5">
          <div
            className={`flex items-center justify-between px-5 py-3.5 rounded-2xl border text-sm font-medium ${
              Math.abs(ibSum) < 0.01
                ? 'bg-emerald-500/10 border-emerald-500/20 text-emerald-400'
                : 'bg-amber-500/10 border-amber-500/20 text-amber-400'
            }`}
          >
            <span className="flex items-center gap-2">
              <Scale size={16} />
              Ingående balanser för {activeFy?.description ?? 'aktivt räkenskapsår'} (Debet positivt,
              Kredit negativt)
            </span>
            <span className="font-mono font-bold">Summa: {formatSEK(ibSum)}</span>
          </div>

          {activeFy && !activeFy.isClosed && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (!ibAccountId || !ibAmount) return;
                upsertIbMutation.mutate({
                  fiscalYearId: activeFy.id,
                  accountId: ibAccountId,
                  amount: ibAmount,
                });
              }}
              className="bg-zinc-900 border border-zinc-800 rounded-2xl p-4 grid grid-cols-1 md:grid-cols-12 gap-3"
            >
              <select
                value={ibAccountId}
                onChange={(e) => setIbAccountId(Number(e.target.value))}
                required
                className="md:col-span-6 bg-zinc-800 border border-zinc-700 rounded-xl px-3 py-2 text-sm text-white"
              >
                <option value={0}>Välj balanskonto (1000–2999)...</option>
                {balanceSheetAccounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.accountNumber} — {a.name}
                  </option>
                ))}
              </select>

              <input
                type="text"
                value={ibAmount}
                onChange={(e) => setIbAmount(e.target.value)}
                required
                placeholder="Belopp (t.ex. 25000.00 eller -25000.00)"
                className="md:col-span-4 bg-zinc-800 border border-zinc-700 rounded-xl px-3 py-2 text-sm font-mono text-white placeholder-zinc-500"
              />

              <button
                type="submit"
                disabled={upsertIbMutation.isPending}
                className="md:col-span-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold py-2"
              >
                Spara IB
              </button>
            </form>
          )}

          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
            {openingBalances.length === 0 ? (
              <div className="p-10 text-center text-zinc-500 text-sm">
                Inga ingående balanser registrerade för detta räkenskapsår ännu.
              </div>
            ) : (
              <table className="w-full text-left">
                <thead className="bg-zinc-800/40 border-b border-zinc-800 text-[11px] uppercase text-zinc-400">
                  <tr>
                    <th className="px-5 py-3">Konto</th>
                    <th className="px-5 py-3 text-right">Ingående balans</th>
                    <th className="px-5 py-3 w-16" />
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/60">
                  {openingBalances.map((ob) => (
                    <tr key={ob.id} className="hover:bg-zinc-800/30">
                      <td className="px-5 py-3 text-sm">
                        <span className="font-mono text-blue-400 font-semibold mr-2">
                          {ob.accountNumber}
                        </span>
                        <span className="text-zinc-200">{ob.accountName}</span>
                      </td>
                      <td className="px-5 py-3 text-right font-mono text-sm text-zinc-200">
                        {formatSEK(Number(ob.amount))}
                      </td>
                      <td className="px-5 py-3 text-right">
                        <button
                          onClick={() => deleteIbMutation.mutate(ob.id)}
                          className="text-zinc-500 hover:text-red-400 p-1"
                        >
                          <Trash2 size={15} />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </div>
      )}

      <CreateAccountModal
        isOpen={isCreateModalOpen}
        onClose={() => setIsCreateModalOpen(false)}
        onSuccess={() => {
          setIsCreateModalOpen(false);
          queryClient.invalidateQueries({ queryKey: ['accounts'] });
        }}
      />
    </div>
  );
}
