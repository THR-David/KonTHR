import { useState } from 'react';
import type { Account, NewVerifierLine } from '../types/models';
import { Plus, X, Search, ChevronDown, Scale } from 'lucide-react';
import clsx from 'clsx';

interface TransactionEntryProps {
  accounts: Account[];
  transactions: NewVerifierLine[];
  onTransactionsChange: (transactions: NewVerifierLine[]) => void;
}

export function TransactionEntry({
  accounts,
  transactions,
  onTransactionsChange,
}: TransactionEntryProps) {
  const [searchTerm, setSearchTerm] = useState('');
  const [showAccountPicker, setShowAccountPicker] = useState(false);
  const [activeIndex, setActiveIndex] = useState<number | null>(null);

  const balanceOre = transactions.reduce((sum, t) => {
    const val = parseFloat(t.amount.replace(',', '.'));
    return sum + (isFinite(val) ? Math.round(val * 100) : 0);
  }, 0);

  const isBalanced = balanceOre === 0 && transactions.length >= 2;

  const filteredAccounts = accounts.filter(
    (acc) =>
      acc.name.toLowerCase().includes(searchTerm.toLowerCase()) ||
      acc.accountNumber.toString().includes(searchTerm),
  );

  const getAccount = (id: number) => accounts.find((a) => a.id === id);

  const addTransaction = () => {
    onTransactionsChange([
      ...transactions,
      { accountId: 0, amount: '', description: '' },
    ]);
  };

  const removeTransaction = (index: number) => {
    const updated = [...transactions];
    updated.splice(index, 1);
    onTransactionsChange(updated);
  };

  const updateTransaction = (index: number, field: keyof NewVerifierLine, value: unknown) => {
    const updated = [...transactions];
    updated[index] = { ...updated[index], [field]: value };
    onTransactionsChange(updated);
  };

  const autoBalanceRow = (index: number) => {
    const otherOre = transactions.reduce((sum, t, idx) => {
      if (idx === index) return sum;
      const val = parseFloat(t.amount.replace(',', '.'));
      return sum + (isFinite(val) ? Math.round(val * 100) : 0);
    }, 0);
    if (otherOre !== 0) {
      updateTransaction(index, 'amount', (-otherOre / 100).toFixed(2));
    }
  };

  const selectAccount = (accountId: number) => {
    if (activeIndex !== null) {
      updateTransaction(activeIndex, 'accountId', accountId);
      setActiveIndex(null);
      setShowAccountPicker(false);
      setSearchTerm('');
    }
  };

  return (
    <div className="space-y-3">
      {/* Balance Indicator */}
      <div
        className={clsx(
          'flex items-center justify-between px-4 py-2.5 rounded-xl border text-sm font-medium',
          isBalanced
            ? 'bg-emerald-500/10 border-emerald-500/20 text-emerald-400'
            : 'bg-amber-500/10 border-amber-500/20 text-amber-400',
        )}
      >
        <span>{isBalanced ? 'Balanserad kontering' : 'Differens (måste vara 0,00 SEK)'}</span>
        <span className="font-mono font-bold">{(balanceOre / 100).toFixed(2)} SEK</span>
      </div>

      <div className="border border-zinc-800 rounded-xl overflow-hidden bg-zinc-950/50">
        <table className="w-full table-fixed">
          <thead className="bg-zinc-800/50 border-b border-zinc-800">
            <tr>
              <th className="px-3 py-2.5 text-left text-[11px] font-semibold text-zinc-400 uppercase tracking-wider w-[38%]">
                Konto
              </th>
              <th className="px-2 py-2.5 text-left text-[11px] font-semibold text-zinc-400 uppercase tracking-wider w-[24%]">
                Text
              </th>
              <th className="px-2 py-2.5 text-right text-[11px] font-semibold text-zinc-400 uppercase tracking-wider w-[15%]">
                Debet
              </th>
              <th className="px-2 py-2.5 text-right text-[11px] font-semibold text-zinc-400 uppercase tracking-wider w-[15%]">
                Kredit
              </th>
              <th className="px-2 py-2.5 w-[8%]" />
            </tr>
          </thead>
          <tbody className="divide-y divide-zinc-800/70">
            {transactions.map((transaction, index) => {
              const account = getAccount(transaction.accountId);
              const parsed = parseFloat(transaction.amount.replace(',', '.'));
              const isDebit = isFinite(parsed) && parsed > 0;
              const isCredit = isFinite(parsed) && parsed < 0;

              return (
                <tr key={index} className="hover:bg-zinc-800/20">
                  <td className="px-3 py-2">
                    <button
                      type="button"
                      onClick={() => {
                        setActiveIndex(index);
                        setShowAccountPicker(true);
                      }}
                      className={clsx(
                        'text-left w-full rounded-lg px-2.5 py-1.5 text-xs transition-all border flex items-center justify-between gap-2',
                        account
                          ? 'bg-zinc-800 border-zinc-700 hover:border-zinc-500 text-zinc-100'
                          : 'bg-zinc-900 border-dashed border-zinc-700 hover:border-blue-500 text-zinc-500',
                      )}
                    >
                      {account ? (
                        <span className="truncate">
                          <span className="font-mono text-blue-400 mr-1.5">
                            {account.accountNumber}
                          </span>
                          {account.name}
                        </span>
                      ) : (
                        <span className="flex items-center gap-1.5">
                          <Search size={12} /> Välj konto...
                        </span>
                      )}
                      <ChevronDown size={13} className="opacity-50 shrink-0" />
                    </button>
                  </td>
                  <td className="px-3 py-2">
                    <input
                      type="text"
                      value={transaction.description || ''}
                      onChange={(e) => updateTransaction(index, 'description', e.target.value)}
                      placeholder="Valfri radtext..."
                      className="w-full px-2.5 py-1.5 bg-transparent border border-transparent hover:border-zinc-700 focus:border-blue-500 rounded-lg text-xs text-zinc-200 placeholder-zinc-600 focus:outline-none"
                    />
                  </td>
                  <td className="px-3 py-2">
                    <input
                      type="number"
                      step="0.01"
                      min="0"
                      value={isDebit ? transaction.amount : ''}
                      onChange={(e) => updateTransaction(index, 'amount', e.target.value)}
                      placeholder="0.00"
                      className="w-full px-2.5 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg text-xs text-right text-zinc-100 focus:outline-none focus:border-blue-500 font-mono"
                    />
                  </td>
                  <td className="px-3 py-2">
                    <input
                      type="number"
                      step="0.01"
                      min="0"
                      value={isCredit ? Math.abs(parsed).toString() : ''}
                      onChange={(e) => {
                        const val = e.target.value;
                        updateTransaction(
                          index,
                          'amount',
                          val ? (-Math.abs(parseFloat(val))).toString() : '',
                        );
                      }}
                      placeholder="0.00"
                      className="w-full px-2.5 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg text-xs text-right text-zinc-100 focus:outline-none focus:border-blue-500 font-mono"
                    />
                  </td>
                  <td className="px-2 py-2">
                    <div className="flex items-center justify-end gap-1">
                      <button
                        type="button"
                        title="Balansera denna rad automatiskt"
                        onClick={() => autoBalanceRow(index)}
                        className="p-1 text-zinc-500 hover:text-blue-400 transition-colors"
                      >
                        <Scale size={14} />
                      </button>
                      <button
                        type="button"
                        title="Ta bort rad"
                        onClick={() => removeTransaction(index)}
                        className="p-1 text-zinc-500 hover:text-red-400 transition-colors"
                      >
                        <X size={14} />
                      </button>
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>

        {transactions.length === 0 && (
          <div className="p-6 text-center text-zinc-500 text-xs">
            Välj en snabbmall ovan eller klicka "Lägg till rad" nedan.
          </div>
        )}

        <button
          type="button"
          onClick={addTransaction}
          className="w-full bg-zinc-800/30 hover:bg-zinc-800/60 px-4 py-2.5 border-t border-zinc-800 flex items-center gap-2 text-xs text-blue-400 hover:text-blue-300 font-medium transition-colors"
        >
          <Plus size={14} />
          Lägg till konteringsrad
        </button>
      </div>

      {/* Account Picker Modal */}
      {showAccountPicker && (
        <div className="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4 z-[70]">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl shadow-2xl max-w-xl w-full max-h-[75vh] overflow-hidden flex flex-col">
            <div className="px-5 py-4 border-b border-zinc-800">
              <h3 className="text-base font-semibold text-white">Välj BAS-konto</h3>
              <div className="relative mt-3">
                <Search
                  className="absolute left-3 top-1/2 -translate-y-1/2 text-zinc-500"
                  size={16}
                />
                <input
                  type="text"
                  value={searchTerm}
                  onChange={(e) => setSearchTerm(e.target.value)}
                  placeholder="Sök kontonummer eller namn (t.ex. 1930, moms, hyra)..."
                  autoFocus
                  className="w-full bg-zinc-800 border border-zinc-700 rounded-xl pl-9 pr-4 py-2 text-sm text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500"
                />
              </div>
            </div>

            <div className="flex-1 overflow-y-auto">
              {filteredAccounts.slice(0, 100).map((account) => (
                <button
                  key={account.id}
                  type="button"
                  onClick={() => selectAccount(account.id)}
                  className="w-full px-5 py-2.5 text-left hover:bg-zinc-800 border-b border-zinc-800/50 transition-colors flex items-center justify-between"
                >
                  <div>
                    <span className="font-mono text-blue-400 font-semibold mr-2.5 text-sm">
                      {account.accountNumber}
                    </span>
                    <span className="text-sm text-zinc-200">{account.name}</span>
                  </div>
                  <span className="text-[11px] text-zinc-500">{account.accountType}</span>
                </button>
              ))}
              {filteredAccounts.length === 0 && (
                <div className="px-6 py-10 text-center text-zinc-500 text-sm">
                  Inga konton hittades
                </div>
              )}
            </div>

            <div className="px-5 py-3 border-t border-zinc-800 bg-zinc-900">
              <button
                type="button"
                onClick={() => {
                  setShowAccountPicker(false);
                  setSearchTerm('');
                  setActiveIndex(null);
                }}
                className="w-full py-2 bg-zinc-800 hover:bg-zinc-700 text-zinc-300 rounded-xl text-sm font-medium"
              >
                Avbryt
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
