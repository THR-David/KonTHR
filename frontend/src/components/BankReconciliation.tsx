import { useRef, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  clearBankTransactions,
  createBankRule,
  deleteBankRule,
  getActiveFiscalYear,
  getBankOverview,
  getBankRules,
  getTemplates,
  importBankCsv,
  quickBookBankRow,
  setBankIgnored,
  updateBankRule,
} from '../api/client';
import type {
  BankImportSummary,
  BankRule,
  BankTransactionView,
  UpsertBankRule,
} from '../types/models';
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
  Zap,
  Sparkles,
  Plus,
  Pencil,
  SlidersHorizontal,
  X,
} from 'lucide-react';

const DIRECTION_LABELS: Record<'any' | 'in' | 'out', string> = {
  in: 'Inbetalning (+)',
  out: 'Utbetalning (-)',
  any: 'Båda (+ / -)',
};

export default function BankReconciliation() {
  const queryClient = useQueryClient();
  const fileRef = useRef<HTMLInputElement>(null);
  const [filter, setFilter] = useState<'unmatched' | 'all'>('unmatched');
  const [importInfo, setImportInfo] = useState<BankImportSummary | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [bookingRow, setBookingRow] = useState<BankTransactionView | null>(null);

  // Bank Rules state
  const [showRulesPanel, setShowRulesPanel] = useState(false);
  const [showRuleModal, setShowRuleModal] = useState(false);
  const [editingRule, setEditingRule] = useState<BankRule | null>(null);
  const [ruleForm, setRuleForm] = useState<UpsertBankRule>({
    name: '',
    pattern: '',
    direction: 'in',
    templateId: 0,
    descriptionOverride: '',
    priority: 50,
  });
  const [bulkBooking, setBulkBooking] = useState(false);

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const { data: overview, isLoading } = useQuery({
    queryKey: ['bankOverview', activeFy?.id],
    queryFn: () => getBankOverview(activeFy?.id),
  });

  const { data: rules = [] } = useQuery({
    queryKey: ['bankRules'],
    queryFn: getBankRules,
  });

  const { data: templates = [] } = useQuery({
    queryKey: ['templates'],
    queryFn: getTemplates,
  });

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ['bankOverview'] });
    queryClient.invalidateQueries({ queryKey: ['bankRules'] });
    queryClient.invalidateQueries({ queryKey: ['verifiers'] });
    queryClient.invalidateQueries({ queryKey: ['accountBalances'] });
    queryClient.invalidateQueries({ queryKey: ['incomeStatement'] });
    queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
  };

  const importMutation = useMutation({
    mutationFn: importBankCsv,
    onSuccess: (summary) => {
      setImportInfo(summary);
      queryClient.invalidateQueries({ queryKey: ['bankOverview'] });
    },
  });

  const ignoreMutation = useMutation({
    mutationFn: ({ id, ignored }: { id: number; ignored: boolean }) => setBankIgnored(id, ignored),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['bankOverview'] }),
  });

  const clearMutation = useMutation({
    mutationFn: clearBankTransactions,
    onSuccess: () => {
      setImportInfo(null);
      queryClient.invalidateQueries({ queryKey: ['bankOverview'] });
    },
  });

  const saveRuleMutation = useMutation({
    mutationFn: () =>
      editingRule ? updateBankRule(editingRule.id, ruleForm) : createBankRule(ruleForm),
    onSuccess: () => {
      setShowRuleModal(false);
      setEditingRule(null);
      invalidateAll();
    },
  });

  const deleteRuleMutation = useMutation({
    mutationFn: deleteBankRule,
    onSuccess: () => invalidateAll(),
  });

  const quickBookMutation = useMutation({
    mutationFn: (row: BankTransactionView) => {
      const rule = row.suggestedRule!;
      return quickBookBankRow(row.id, {
        templateId: rule.templateId,
        descriptionOverride: rule.descriptionOverride || undefined,
        fiscalYearId: activeFy?.id,
      });
    },
    onSuccess: (ver) => {
      setNotice(`Snabb-bokförde verifikat ${ver.series}${ver.number}: ${ver.description}`);
      invalidateAll();
    },
  });

  const openNewRuleModal = (fromRow?: BankTransactionView) => {
    setEditingRule(null);
    const defaultTpl =
      (fromRow &&
        templates.find((t) =>
          fromRow.amount > 0 ? t.name === 'Egen insättning' : t.name === 'Eget uttag',
        )) ||
      templates[0];

    if (fromRow) {
      // Suggest the most specific identifier (reference / account number if present, else description)
      const suggestedPattern = fromRow.reference.trim() || fromRow.description.trim();
      setRuleForm({
        name: fromRow.description.trim().slice(0, 40),
        pattern: suggestedPattern,
        direction: fromRow.amount >= 0 ? 'in' : 'out',
        templateId: fromRow.suggestedRule?.templateId || defaultTpl?.id || 0,
        descriptionOverride: '',
        priority: 50,
      });
    } else {
      setRuleForm({
        name: '',
        pattern: '',
        direction: 'in',
        templateId: defaultTpl?.id || 0,
        descriptionOverride: '',
        priority: 50,
      });
    }
    setShowRuleModal(true);
  };

  const openEditRuleModal = (rule: BankRule) => {
    setEditingRule(rule);
    setRuleForm({
      name: rule.name,
      pattern: rule.pattern,
      direction: rule.direction,
      templateId: rule.templateId,
      descriptionOverride: rule.descriptionOverride,
      priority: rule.priority,
    });
    setShowRuleModal(true);
  };

  const rows = (overview?.transactions ?? []).filter((r) => {
    if (filter === 'unmatched') return !r.matchedVerifier && !r.ignored;
    return true;
  });

  const customRuleMatchedRows = (overview?.transactions ?? []).filter(
    (r) => !r.matchedVerifier && !r.ignored && r.suggestedRule?.isCustomRule,
  );

  const handleBulkQuickBook = async () => {
    if (customRuleMatchedRows.length === 0) return;
    if (
      !confirm(
        `Snabb-bokföra ${customRuleMatchedRows.length} bankrader som matchar dina bankregler? (Varje rad skapar ett eget balanserat verifikat kopplat till bankraden.)`,
      )
    ) {
      return;
    }
    setBulkBooking(true);
    setNotice(null);
    let okCount = 0;
    let errMsg: string | null = null;
    for (const r of customRuleMatchedRows) {
      try {
        await quickBookBankRow(r.id, {
          templateId: r.suggestedRule!.templateId,
          descriptionOverride: r.suggestedRule!.descriptionOverride || undefined,
          fiscalYearId: activeFy?.id,
        });
        okCount += 1;
      } catch (e) {
        errMsg = String(e);
      }
    }
    setBulkBooking(false);
    invalidateAll();
    setNotice(
      errMsg
        ? `Snabb-bokförde ${okCount} rader (någon rad hoppades över: ${errMsg}).`
        : `Snabb-bokförde alla ${okCount} regel-matchade bankrader!`,
    );
  };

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
              Importera kontoutdrag, stäm av mot 1930 och skapa egna bankregler (t.ex. SJV-stöd &amp;
              återkommande överföringar)
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <button
            onClick={() => setShowRulesPanel((v) => !v)}
            className={`flex items-center gap-2 px-3.5 py-2 rounded-xl text-sm font-semibold border transition-colors ${
              showRulesPanel
                ? 'bg-purple-600/20 text-purple-300 border-purple-500/40'
                : 'bg-zinc-900 hover:bg-zinc-800 text-zinc-200 border-zinc-700'
            }`}
          >
            <SlidersHorizontal size={15} />
            Bankregler ({rules.length})
          </button>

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
                if (
                  confirm('Rensa alla importerade bankrader? (Påverkar INTE dina bokförda verifikat)')
                ) {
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

      {/* Collapsible Bank Rules Manager */}
      {showRulesPanel && (
        <div className="bg-zinc-900 border border-purple-500/30 rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-sm font-bold text-white flex items-center gap-2">
                <Zap size={16} className="text-purple-400" />
                Smarta bankregler (igenkänning av banktext &amp; kontonummer)
              </h2>
              <p className="text-xs text-zinc-400 mt-0.5">
                Separera flera sökord med komma (t.ex.{' '}
                <code className="text-zinc-300">stöd sjv, jordbruksverket</code>). Kontonummer
                matchas även om mellanslag/bindestreck skiljer sig. Du kan även klicka{' '}
                <strong className="text-zinc-200">+ Regel</strong> direkt på valfri rad i listan
                nedan!
              </p>
            </div>
            <button
              onClick={() => openNewRuleModal()}
              className="flex items-center gap-1.5 px-3.5 py-2 bg-purple-600 hover:bg-purple-500 text-white rounded-xl text-xs font-semibold"
            >
              <Plus size={14} /> Ny bankregel
            </button>
          </div>

          {rules.length === 0 ? (
            <div className="text-xs text-zinc-500 py-4 text-center">
              Inga bankregler ännu — klicka &quot;Ny bankregel&quot; eller &quot;+ Regel&quot; på en
              bankrad.
            </div>
          ) : (
            <div className="divide-y divide-zinc-800 border border-zinc-800 rounded-xl overflow-hidden bg-zinc-950/50">
              {rules.map((rule) => (
                <div
                  key={rule.id}
                  className="px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs"
                >
                  <div className="space-y-0.5 min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-semibold text-white">{rule.name}</span>
                      <span
                        className={`px-2 py-0.5 rounded-full text-[10px] font-medium border ${
                          rule.direction === 'in'
                            ? 'bg-emerald-500/10 text-emerald-300 border-emerald-500/20'
                            : rule.direction === 'out'
                              ? 'bg-amber-500/10 text-amber-300 border-amber-500/20'
                              : 'bg-zinc-800 text-zinc-300 border-zinc-700'
                        }`}
                      >
                        {DIRECTION_LABELS[rule.direction]}
                      </span>
                      <span className="text-purple-300 font-medium">→ {rule.templateName}</span>
                    </div>
                    <div className="text-zinc-400 font-mono text-[11px] truncate">
                      Matchar: {rule.pattern}
                      {rule.descriptionOverride && (
                        <span className="text-zinc-500 font-sans ml-2">
                          · Text: &quot;{rule.descriptionOverride}&quot;
                        </span>
                      )}
                    </div>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      onClick={() => openEditRuleModal(rule)}
                      className="p-1.5 text-zinc-400 hover:text-white rounded-lg hover:bg-zinc-800"
                      title="Redigera regel"
                    >
                      <Pencil size={13} />
                    </button>
                    <button
                      onClick={() => {
                        if (confirm(`Ta bort bankregeln "${rule.name}"?`)) {
                          deleteRuleMutation.mutate(rule.id);
                        }
                      }}
                      className="p-1.5 text-zinc-500 hover:text-red-400 rounded-lg hover:bg-zinc-800"
                      title="Ta bort regel"
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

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
          {customRuleMatchedRows.length > 0 && (
            <div className="text-xs text-purple-300 mt-1">
              varav {customRuleMatchedRows.length} matchade av dina regler
            </div>
          )}
        </div>
      </div>

      {importInfo && (
        <div className="bg-emerald-500/10 border border-emerald-500/20 text-emerald-300 rounded-xl px-4 py-3 text-xs flex items-center gap-2">
          <CheckCircle2 size={15} />
          Importerade <strong>{importInfo.imported}</strong> nya bankrader (
          {importInfo.duplicatesSkipped} redan importerade hoppades över).
        </div>
      )}

      {notice && (
        <div className="bg-emerald-500/10 border border-emerald-500/20 text-emerald-300 rounded-xl px-4 py-3 text-xs flex items-center justify-between gap-2">
          <span className="flex items-center gap-2">
            <CheckCircle2 size={15} /> {notice}
          </span>
          <button onClick={() => setNotice(null)} className="text-emerald-400 hover:text-white">
            <X size={14} />
          </button>
        </div>
      )}

      {(importMutation.isError || quickBookMutation.isError) && (
        <div className="bg-red-500/10 border border-red-500/20 text-red-300 rounded-xl px-4 py-3 text-xs flex items-center gap-2">
          <AlertCircle size={15} />{' '}
          {String(importMutation.error || quickBookMutation.error)}
        </div>
      )}

      {/* Filter & Bulk Action Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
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

        {customRuleMatchedRows.length > 0 && (
          <button
            onClick={handleBulkQuickBook}
            disabled={bulkBooking}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 bg-purple-600 hover:bg-purple-500 disabled:opacity-50 text-white rounded-xl text-xs font-semibold transition-colors"
          >
            <Zap size={14} />
            {bulkBooking
              ? 'Bokför...'
              : `Snabb-bokför alla regel-matchade (${customRuleMatchedRows.length} st)`}
          </button>
        )}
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
                  <th className="px-4 py-3">Banktext &amp; Förslag</th>
                  <th className="px-4 py-3 text-right w-32">Belopp</th>
                  <th className="px-4 py-3 w-32">Status</th>
                  <th className="px-5 py-3 text-right">Åtgärd</th>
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
                      {!r.matchedVerifier && !r.ignored && r.suggestedRule && (
                        <div className="mt-1">
                          <span
                            className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium border ${
                              r.suggestedRule.isCustomRule
                                ? 'bg-purple-500/15 text-purple-300 border-purple-500/30'
                                : 'bg-blue-500/10 text-blue-300 border-blue-500/20'
                            }`}
                          >
                            {r.suggestedRule.isCustomRule ? (
                              <Zap size={11} />
                            ) : (
                              <Sparkles size={11} />
                            )}
                            {r.suggestedRule.ruleName}
                          </span>
                        </div>
                      )}
                    </td>
                    <td
                      className={`px-4 py-3 text-right font-mono font-medium whitespace-nowrap ${
                        r.amount >= 0 ? 'text-emerald-400' : 'text-zinc-200'
                      }`}
                    >
                      {formatSEK(r.amount)}
                    </td>
                    <td className="px-4 py-3 whitespace-nowrap">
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
                    <td className="px-5 py-3 text-right whitespace-nowrap">
                      {!r.matchedVerifier && !r.ignored && (
                        <div className="inline-flex items-center gap-1.5">
                          {r.suggestedRule?.isCustomRule && (
                            <button
                              onClick={() => quickBookMutation.mutate(r)}
                              disabled={quickBookMutation.isPending}
                              title={`1-klicks bokföring med mallen "${r.suggestedRule.templateName}"`}
                              className="inline-flex items-center gap-1 px-2.5 py-1.5 bg-purple-600 hover:bg-purple-500 disabled:opacity-50 text-white rounded-lg text-xs font-semibold"
                            >
                              <Zap size={12} /> Snabb-bokför
                            </button>
                          )}
                          <button
                            onClick={() => setBookingRow(r)}
                            className="inline-flex items-center gap-1 px-3 py-1.5 bg-blue-600 hover:bg-blue-500 text-white rounded-lg text-xs font-semibold"
                          >
                            Bokför <ArrowRight size={12} />
                          </button>
                          <button
                            onClick={() => openNewRuleModal(r)}
                            title="Skapa bankregel från denna rad"
                            className="px-2 py-1.5 bg-zinc-800 hover:bg-zinc-700 text-zinc-300 border border-zinc-700 rounded-lg text-xs font-medium"
                          >
                            + Regel
                          </button>
                          <button
                            onClick={() => ignoreMutation.mutate({ id: r.id, ignored: true })}
                            title="Ignorera rad"
                            className="p-1.5 text-zinc-500 hover:text-zinc-200"
                          >
                            <EyeOff size={14} />
                          </button>
                        </div>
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

      {/* Create / Edit Bank Rule Modal */}
      {showRuleModal && (
        <div className="fixed inset-0 bg-zinc-950/80 backdrop-blur-sm flex items-center justify-center p-4 z-50">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-lg w-full overflow-hidden shadow-2xl">
            <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
              <h2 className="text-base font-bold text-white flex items-center gap-2">
                <Zap size={16} className="text-purple-400" />
                {editingRule ? 'Redigera bankregel' : 'Ny bankregel'}
              </h2>
              <button
                onClick={() => setShowRuleModal(false)}
                className="text-zinc-400 hover:text-white"
              >
                <X size={18} />
              </button>
            </div>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                saveRuleMutation.mutate();
              }}
              className="p-6 space-y-4"
            >
              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                  Regelnamn
                </label>
                <input
                  type="text"
                  required
                  value={ruleForm.name}
                  onChange={(e) => setRuleForm({ ...ruleForm, name: e.target.value })}
                  placeholder="t.ex. Egen insättning privatkonto"
                  className="w-full px-3.5 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                  Om banktext eller referens innehåller (kommaseparerat)
                </label>
                <input
                  type="text"
                  required
                  value={ruleForm.pattern}
                  onChange={(e) => setRuleForm({ ...ruleForm, pattern: e.target.value })}
                  placeholder="t.ex. 8327-9 123 456 eller stöd sjv, jordbruksverket"
                  className="w-full px-3.5 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white"
                />
                <p className="text-[11px] text-zinc-500 mt-1">
                  Kontonummer matchar automatiskt även om banken ändrar mellanslag/bindestreck.
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Riktning
                  </label>
                  <select
                    value={ruleForm.direction}
                    onChange={(e) =>
                      setRuleForm({
                        ...ruleForm,
                        direction: e.target.value as 'any' | 'in' | 'out',
                      })
                    }
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  >
                    <option value="in">Inbetalning (+)</option>
                    <option value="out">Utbetalning (-)</option>
                    <option value="any">Båda (+ / -)</option>
                  </select>
                </div>

                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Bokföringsmall
                  </label>
                  <select
                    required
                    value={ruleForm.templateId}
                    onChange={(e) =>
                      setRuleForm({ ...ruleForm, templateId: Number(e.target.value) })
                    }
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  >
                    {templates.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.name}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                  Valfri verifikattext (lämna tom för bankens text)
                </label>
                <input
                  type="text"
                  value={ruleForm.descriptionOverride || ''}
                  onChange={(e) =>
                    setRuleForm({ ...ruleForm, descriptionOverride: e.target.value })
                  }
                  placeholder="t.ex. Egen insättning från privatkonto"
                  className="w-full px-3.5 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                />
              </div>

              {saveRuleMutation.isError && (
                <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl p-3">
                  {String(saveRuleMutation.error)}
                </div>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setShowRuleModal(false)}
                  className="px-4 py-2 bg-zinc-800 text-zinc-300 rounded-xl text-sm"
                >
                  Avbryt
                </button>
                <button
                  type="submit"
                  disabled={saveRuleMutation.isPending}
                  className="px-4 py-2 bg-purple-600 hover:bg-purple-500 text-white rounded-xl text-sm font-semibold"
                >
                  {saveRuleMutation.isPending ? 'Sparar...' : 'Spara regel'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      <CreateVerifierModal
        isOpen={!!bookingRow}
        onClose={() => {
          setBookingRow(null);
          invalidateAll();
        }}
        initialBankRow={bookingRow}
      />
    </div>
  );
}
