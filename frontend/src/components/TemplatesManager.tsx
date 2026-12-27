import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  createTemplate,
  deleteTemplate,
  getAccounts,
  getTemplates,
  updateTemplate,
} from '../api/client';
import type {
  TemplateLineInput,
  UpsertVerifierTemplate,
  VerifierTemplate,
  VerifierTemplateLine,
} from '../types/models';
import { Plus, Pencil, Trash2, X, Sparkles, Tag } from 'lucide-react';

const AMOUNT_MODE_LABELS: Record<VerifierTemplateLine['amountMode'], string> = {
  total: 'Totalbelopp (100%)',
  net_25: 'Netto exkl. 25% moms',
  vat_25: 'Moms 25% av total',
  net_12: 'Netto exkl. 12% moms',
  vat_12: 'Moms 12% av total',
  net_6: 'Netto exkl. 6% moms',
  vat_6: 'Moms 6% av total',
  vat_25_of_total: 'Omvänd moms (+25% av netto)',
  pct_total: 'Andel av total (t.ex. 2/3 eller 50%)',
  pct_net_25: 'Andel av netto exkl. 25% moms (t.ex. 2/3)',
  pct_vat_25: 'Andel av 25% moms (t.ex. 2/3)',
  fixed: 'Fast belopp (SEK)',
  remainder: 'Resterande (balanserar)',
};

const MODE_USES_PARAM = (mode: VerifierTemplateLine['amountMode']) =>
  mode === 'fixed' || mode === 'pct_total' || mode === 'pct_net_25' || mode === 'pct_vat_25';

export default function TemplatesManager() {
  const queryClient = useQueryClient();
  const [editing, setEditing] = useState<VerifierTemplate | null>(null);
  const [showModal, setShowModal] = useState(false);

  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [defaultSeries, setDefaultSeries] = useState('A');
  const [category, setCategory] = useState('inköp');
  const [matchKeywords, setMatchKeywords] = useState('');
  const [lines, setLines] = useState<TemplateLineInput[]>([
    { accountNumber: 5400, side: 'debit', amountMode: 'net_25', fixedAmount: '', description: 'Kostnad exkl. moms' },
    { accountNumber: 2641, side: 'debit', amountMode: 'vat_25', fixedAmount: '', description: 'Ingående moms 25%' },
    { accountNumber: 1930, side: 'credit', amountMode: 'total', fixedAmount: '', description: 'Betalning företagskonto' },
  ]);

  const { data: templates = [], isLoading } = useQuery({
    queryKey: ['templates'],
    queryFn: getTemplates,
  });

  const { data: accounts = [] } = useQuery({
    queryKey: ['accounts'],
    queryFn: () => getAccounts(false),
  });

  const openCreate = () => {
    setEditing(null);
    setName('');
    setDescription('');
    setDefaultSeries('A');
    setCategory('inköp');
    setMatchKeywords('');
    setLines([
      { accountNumber: 5400, side: 'debit', amountMode: 'net_25', fixedAmount: '', description: 'Kostnad exkl. moms' },
      { accountNumber: 2641, side: 'debit', amountMode: 'vat_25', fixedAmount: '', description: 'Ingående moms 25%' },
      { accountNumber: 1930, side: 'credit', amountMode: 'total', fixedAmount: '', description: 'Betalning företagskonto' },
    ]);
    setShowModal(true);
  };

  const openEdit = (tpl: VerifierTemplate) => {
    setEditing(tpl);
    setName(tpl.name);
    setDescription(tpl.description);
    setDefaultSeries(tpl.defaultSeries);
    setCategory(tpl.category);
    setMatchKeywords(tpl.matchKeywords);
    setLines(
      tpl.lines.map((l) => ({
        accountNumber: l.accountNumber,
        side: l.side,
        amountMode: l.amountMode,
        fixedAmount: l.fixedAmount,
        description: l.description,
      })),
    );
    setShowModal(true);
  };

  const saveMutation = useMutation({
    mutationFn: () => {
      const payload: UpsertVerifierTemplate = {
        name,
        description,
        defaultSeries,
        category,
        matchKeywords,
        lines,
      };
      return editing ? updateTemplate(editing.id, payload) : createTemplate(payload);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['templates'] });
      setShowModal(false);
    },
  });

  const deleteMutation = useMutation({
    mutationFn: deleteTemplate,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['templates'] }),
  });

  const getAccountName = (num: number) =>
    accounts.find((a) => a.accountNumber === num)?.name || '';

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-white flex items-center gap-2">
            <Sparkles size={18} className="text-blue-400" />
            Dina bokföringsmallar ({templates.length})
          </h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            Används vid både manuell bokföring och automatisk autofyllning av kvitton från
            Paperless-ngx (via nyckelord). Du kan också spara vilket befintligt verifikat som helst
            som mall!
          </p>
        </div>

        <button
          onClick={openCreate}
          className="flex items-center gap-2 px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-xs font-semibold"
        >
          <Plus size={15} /> Ny mall
        </button>
      </div>

      {isLoading ? (
        <div className="py-12 text-center text-zinc-500 text-sm">Laddar mallar...</div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {templates.map((tpl) => (
            <div
              key={tpl.id}
              className="bg-zinc-900 border border-zinc-800 hover:border-zinc-700 rounded-2xl p-5 flex flex-col justify-between gap-4 transition-colors"
            >
              <div className="space-y-3">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <h3 className="font-bold text-white text-sm">{tpl.name}</h3>
                      <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-400 border border-zinc-700">
                        Serie {tpl.defaultSeries}
                      </span>
                    </div>
                    {tpl.description && (
                      <p className="text-xs text-zinc-400 mt-0.5">{tpl.description}</p>
                    )}
                  </div>

                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      onClick={() => openEdit(tpl)}
                      title="Redigera mall"
                      className="p-1.5 text-zinc-400 hover:text-white hover:bg-zinc-800 rounded-lg"
                    >
                      <Pencil size={14} />
                    </button>
                    <button
                      onClick={() => {
                        if (confirm(`Ta bort mallen "${tpl.name}"?`)) {
                          deleteMutation.mutate(tpl.id);
                        }
                      }}
                      title="Ta bort mall"
                      className="p-1.5 text-zinc-500 hover:text-red-400 hover:bg-zinc-800 rounded-lg"
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                </div>

                {/* Lines preview */}
                <div className="bg-zinc-950/60 border border-zinc-800/80 rounded-xl p-3 space-y-1.5 text-xs">
                  {tpl.lines.map((l) => (
                    <div key={l.id} className="flex items-center justify-between gap-2">
                      <div className="truncate">
                        <span className="font-mono text-blue-400 font-semibold mr-1.5">
                          {l.accountNumber}
                        </span>
                        <span className="text-zinc-300">
                          {getAccountName(l.accountNumber) || l.description}
                        </span>
                      </div>
                      <span
                        className={`font-mono text-[11px] shrink-0 ${
                          l.side === 'debit' ? 'text-emerald-400' : 'text-amber-400'
                        }`}
                      >
                        {l.side === 'debit' ? 'D' : 'K'} ·{' '}
                        {l.amountMode === 'fixed' && l.fixedAmount
                          ? `${l.fixedAmount} kr`
                          : AMOUNT_MODE_LABELS[l.amountMode]}
                      </span>
                    </div>
                  ))}
                </div>

                {tpl.matchKeywords && (
                  <div className="flex items-start gap-1.5 text-[11px] text-zinc-500">
                    <Tag size={12} className="mt-0.5 shrink-0 text-emerald-500/70" />
                    <span className="line-clamp-2">
                      Paperless-autofyll: <span className="text-zinc-400">{tpl.matchKeywords}</span>
                    </span>
                  </div>
                )}
              </div>

              <div className="text-[11px] text-zinc-500 flex items-center justify-between pt-2 border-t border-zinc-800/60">
                <span className="capitalize">{tpl.category}</span>
                <span>Använd {tpl.usageCount} ggr</span>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Create / Edit Template Modal */}
      {showModal && (
        <div className="fixed inset-0 bg-zinc-950/85 backdrop-blur-sm z-50 flex items-center justify-center p-4">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-3xl w-full max-h-[90vh] flex flex-col overflow-hidden shadow-2xl">
            <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
              <h3 className="text-lg font-bold text-white">
                {editing ? `Redigera mall: ${editing.name}` : 'Ny bokföringsmall'}
              </h3>
              <button onClick={() => setShowModal(false)} className="text-zinc-400 hover:text-white">
                <X size={18} />
              </button>
            </div>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                saveMutation.mutate();
              }}
              className="flex-1 overflow-y-auto p-6 space-y-4"
            >
              <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
                <div className="md:col-span-6">
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Mallnamn *
                  </label>
                  <input
                    type="text"
                    required
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="t.ex. Månatlig lokalhyra"
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div className="md:col-span-3">
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Serie
                  </label>
                  <select
                    value={defaultSeries}
                    onChange={(e) => setDefaultSeries(e.target.value)}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  >
                    <option value="A">A</option>
                    <option value="B">B</option>
                    <option value="KI">KI</option>
                    <option value="KU">KU</option>
                  </select>
                </div>
                <div className="md:col-span-3">
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Kategori
                  </label>
                  <select
                    value={category}
                    onChange={(e) => setCategory(e.target.value)}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  >
                    <option value="inköp">Inköp</option>
                    <option value="försäljning">Försäljning</option>
                    <option value="eget">Eget kapital</option>
                    <option value="lån">Lån</option>
                    <option value="övrigt">Övrigt</option>
                  </select>
                </div>
              </div>

              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                  Beskrivning (valfri)
                </label>
                <input
                  type="text"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                  Paperless-ngx nyckelord för automatisk matchning (kommaseparerade)
                </label>
                <input
                  type="text"
                  value={matchKeywords}
                  onChange={(e) => setMatchKeywords(e.target.value)}
                  placeholder="t.ex. bauhaus,biltema,jula,clas ohlson"
                  className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-2">
                  Konteringsrader
                </label>
                <div className="border border-zinc-800 rounded-xl overflow-hidden bg-zinc-950/50">
                  <table className="w-full text-xs">
                    <thead className="bg-zinc-800/50 text-zinc-400 uppercase text-[10px]">
                      <tr>
                        <th className="px-2 py-2 text-left w-24">BAS-konto</th>
                        <th className="px-2 py-2 text-left w-24">Sida</th>
                        <th className="px-2 py-2 text-left">Beräkning</th>
                        <th className="px-2 py-2 text-left w-28">Fast / Andel</th>
                        <th className="px-2 py-2 text-left">Radtext</th>
                        <th className="px-2 py-2 w-8" />
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-800">
                      {lines.map((l, idx) => (
                        <tr key={idx}>
                          <td className="px-2 py-2">
                            <input
                              type="number"
                              min={1000}
                              max={9999}
                              required
                              value={l.accountNumber}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], accountNumber: Number(e.target.value) };
                                setLines(next);
                              }}
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-700 rounded-lg font-mono text-white"
                            />
                          </td>
                          <td className="px-2 py-2">
                            <select
                              value={l.side}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = {
                                  ...next[idx],
                                  side: e.target.value as 'debit' | 'credit',
                                };
                                setLines(next);
                              }}
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-700 rounded-lg text-white"
                            >
                              <option value="debit">Debet</option>
                              <option value="credit">Kredit</option>
                            </select>
                          </td>
                          <td className="px-2 py-2">
                            <select
                              value={l.amountMode}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = {
                                  ...next[idx],
                                  amountMode: e.target.value as VerifierTemplateLine['amountMode'],
                                };
                                setLines(next);
                              }}
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-700 rounded-lg text-white"
                            >
                              {Object.entries(AMOUNT_MODE_LABELS).map(([k, label]) => (
                                <option key={k} value={k}>
                                  {label}
                                </option>
                              ))}
                            </select>
                          </td>
                          <td className="px-2 py-2">
                            <input
                              type="text"
                              disabled={!MODE_USES_PARAM(l.amountMode)}
                              value={l.fixedAmount || ''}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], fixedAmount: e.target.value };
                                setLines(next);
                              }}
                              placeholder={
                                l.amountMode === 'fixed'
                                  ? '0.00'
                                  : MODE_USES_PARAM(l.amountMode)
                                    ? '2/3 eller 50%'
                                    : '—'
                              }
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-700 rounded-lg font-mono text-white disabled:opacity-40"
                            />
                          </td>
                          <td className="px-2 py-2">
                            <input
                              type="text"
                              value={l.description || ''}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], description: e.target.value };
                                setLines(next);
                              }}
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-700 rounded-lg text-white"
                            />
                          </td>
                          <td className="px-2 py-2 text-center">
                            {lines.length > 2 && (
                              <button
                                type="button"
                                onClick={() => setLines(lines.filter((_, i) => i !== idx))}
                                className="text-zinc-500 hover:text-red-400"
                              >
                                <X size={14} />
                              </button>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  <button
                    type="button"
                    onClick={() =>
                      setLines([
                        ...lines,
                        {
                          accountNumber: 5400,
                          side: 'debit',
                          amountMode: 'remainder',
                          fixedAmount: '',
                          description: '',
                        },
                      ])
                    }
                    className="w-full py-2 px-3 bg-zinc-800/30 hover:bg-zinc-800/60 text-blue-400 text-xs font-medium text-left border-t border-zinc-800"
                  >
                    + Lägg till rad
                  </button>
                </div>
              </div>

              {saveMutation.isError && (
                <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl p-3">
                  {String(saveMutation.error)}
                </div>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setShowModal(false)}
                  className="px-4 py-2 bg-zinc-800 text-zinc-300 rounded-xl text-sm"
                >
                  Avbryt
                </button>
                <button
                  type="submit"
                  disabled={saveMutation.isPending}
                  className="px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold"
                >
                  {saveMutation.isPending ? 'Sparar...' : 'Spara mall'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
