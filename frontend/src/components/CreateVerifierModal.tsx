import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  applyTemplate,
  createVerifierFull,
  getAccounts,
  getActiveFiscalYear,
  getNextVerifierNumber,
  getPaperlessDocuments,
  getPaperlessStatus,
  getPaperlessSuggestion,
  getTemplates,
  linkBankVerifier,
  paperlessPreviewUrl,
  paperlessThumbUrl,
  uploadAttachment,
} from '../api/client';
import type {
  AutofillSuggestion,
  BankTransactionView,
  NewVerifierLine,
  PaperlessDocumentItem,
} from '../types/models';
import { TransactionEntry } from './TransactionEntry';
import {
  X,
  AlertCircle,
  Loader2,
  Sparkles,
  Receipt,
  Paperclip,
  Search,
  Check,
  Wand2,
  ExternalLink,
  Eye,
  EyeOff,
} from 'lucide-react';
import clsx from 'clsx';

interface AttachmentPreview {
  title: string;
  url: string;
  isImage: boolean;
}

interface VerifierBookingFormProps {
  initialPaperlessDoc?: PaperlessDocumentItem | null;
  initialBankRow?: BankTransactionView | null;
  onSuccess: () => void;
  onCancel?: () => void;
  embedded?: boolean;
  onPreviewChange?: (preview: AttachmentPreview | null) => void;
}

export function VerifierBookingForm({
  initialPaperlessDoc,
  initialBankRow,
  onSuccess,
  onCancel,
  embedded = false,
  onPreviewChange,
}: VerifierBookingFormProps) {
  const queryClient = useQueryClient();

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const { data: accounts = [] } = useQuery({
    queryKey: ['accounts'],
    queryFn: () => getAccounts(false),
  });

  const { data: templates = [] } = useQuery({
    queryKey: ['templates'],
    queryFn: getTemplates,
  });

  const { data: paperlessStatus } = useQuery({
    queryKey: ['paperlessStatus'],
    queryFn: getPaperlessStatus,
    retry: false,
  });

  const [series, setSeries] = useState('A');
  const [transactionDate, setTransactionDate] = useState(
    initialPaperlessDoc?.createdDate || new Date().toISOString().split('T')[0],
  );
  const [description, setDescription] = useState(
    initialPaperlessDoc
      ? [initialPaperlessDoc.correspondentName, initialPaperlessDoc.title]
          .filter(Boolean)
          .join(' — ')
      : '',
  );
  const [externalReference, setExternalReference] = useState('');
  const [transactions, setTransactions] = useState<NewVerifierLine[]>([]);

  // Template application state (backed by DB templates!)
  const [selectedTemplateId, setSelectedTemplateId] = useState<number>(0);
  const [templateAmount, setTemplateAmount] = useState('');

  // Linked Paperless doc & Autofill state
  const [linkedDoc, setLinkedDoc] = useState<{ id: number; title: string } | null>(
    initialPaperlessDoc
      ? { id: initialPaperlessDoc.id, title: initialPaperlessDoc.title }
      : null,
  );
  const [autofillInfo, setAutofillInfo] = useState<AutofillSuggestion | null>(null);
  const [autofillLoading, setAutofillLoading] = useState(false);

  const [showPaperlessPicker, setShowPaperlessPicker] = useState(false);
  const [paperlessSearch, setPaperlessSearch] = useState('');
  const [localFile, setLocalFile] = useState<File | null>(null);
  const [validationError, setValidationError] = useState<string | null>(null);

  // Default to first (most-used) template once loaded
  useEffect(() => {
    if (selectedTemplateId === 0 && templates.length > 0) {
      setSelectedTemplateId(templates[0].id);
    }
  }, [templates, selectedTemplateId]);

  const runPaperlessAutofill = async (docId: number) => {
    setAutofillLoading(true);
    try {
      const suggestion = await getPaperlessSuggestion(docId);
      setAutofillInfo(suggestion);
      if (suggestion.series) setSeries(suggestion.series);
      // Keep bank booking date when reconciling from Bank CSV (kontantmetoden uses payment date)
      if (!initialBankRow && suggestion.transactionDate) {
        setTransactionDate(suggestion.transactionDate);
      }
      if (suggestion.description) setDescription(suggestion.description);
      if (suggestion.externalReference) setExternalReference(suggestion.externalReference);
      if (!initialBankRow && suggestion.detectedTotal) {
        setTemplateAmount(suggestion.detectedTotal);
      }
      if (suggestion.matchedTemplateId) setSelectedTemplateId(suggestion.matchedTemplateId);
      if (!initialBankRow && suggestion.lines.length >= 2) {
        setTransactions(suggestion.lines);
      } else if (initialBankRow && suggestion.matchedTemplateId) {
        const absAmt = Math.abs(initialBankRow.amount).toFixed(2);
        applyTemplate(suggestion.matchedTemplateId, absAmt)
          .then((lines) => setTransactions(lines))
          .catch(() => {});
      }
    } catch {
      // Non-fatal: user can still fill manually
    } finally {
      setAutofillLoading(false);
    }
  };

  // Notify parent modal whenever linked Paperless doc or local PDF/image changes for split-screen preview
  useEffect(() => {
    if (!onPreviewChange) return;
    if (linkedDoc) {
      onPreviewChange({
        title: `Paperless #${linkedDoc.id}: ${linkedDoc.title}`,
        url: paperlessPreviewUrl(linkedDoc.id),
        isImage: false,
      });
      return;
    }
    if (localFile) {
      const objUrl = URL.createObjectURL(localFile);
      const isImg =
        localFile.type.startsWith('image/') ||
        /\.(png|jpe?g|webp|gif)$/i.test(localFile.name);
      onPreviewChange({
        title: localFile.name,
        url: objUrl,
        isImage: isImg,
      });
      return () => URL.revokeObjectURL(objUrl);
    }
    onPreviewChange(null);
  }, [linkedDoc, localFile, onPreviewChange]);

  useEffect(() => {
    if (initialPaperlessDoc) {
      setLinkedDoc({ id: initialPaperlessDoc.id, title: initialPaperlessDoc.title });
      runPaperlessAutofill(initialPaperlessDoc.id);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialPaperlessDoc?.id]);

  // Pre-fill & auto-match rule/template when booking from Bank CSV Reconciliation
  useEffect(() => {
    if (!initialBankRow || templates.length === 0) return;
    setTransactionDate(initialBankRow.bookingDate);
    setDescription(
      initialBankRow.suggestedRule?.descriptionOverride?.trim() || initialBankRow.description,
    );
    if (initialBankRow.reference) setExternalReference(initialBankRow.reference);
    const absAmt = Math.abs(initialBankRow.amount).toFixed(2);
    setTemplateAmount(absAmt);

    const hay = `${initialBankRow.description} ${initialBankRow.reference}`.toLowerCase();
    const isIncoming = initialBankRow.amount > 0;
    const matched =
      (initialBankRow.suggestedRule
        ? templates.find((t) => t.id === initialBankRow.suggestedRule!.templateId)
        : undefined) ||
      templates.find((tpl) =>
        tpl.matchKeywords
          .split(',')
          .some((k) => {
            const kw = k.trim().toLowerCase();
            return kw.length >= 2 && hay.includes(kw);
          }),
      ) ||
      templates.find((tpl) =>
        isIncoming ? tpl.category === 'försäljning' : tpl.category === 'inköp',
      ) ||
      templates[0];

    if (matched) {
      setSelectedTemplateId(matched.id);
      setSeries(matched.defaultSeries);
      applyTemplate(matched.id, absAmt)
        .then((lines) => setTransactions(lines))
        .catch(() => {});
    }
  }, [initialBankRow?.id, templates.length]);

  const { data: nextNumber } = useQuery({
    queryKey: ['nextVerifierNumber', series, activeFy?.id],
    queryFn: () => getNextVerifierNumber(series, activeFy?.id),
  });

  const { data: paperlessDocs } = useQuery({
    queryKey: ['paperlessPicker', paperlessSearch],
    queryFn: () =>
      getPaperlessDocuments({ query: paperlessSearch || undefined, unbookedOnly: false }),
    enabled: showPaperlessPicker && !!paperlessStatus?.connected,
  });

  const applyTemplateMutation = useMutation({
    mutationFn: () => applyTemplate(selectedTemplateId, templateAmount || '0.00'),
    onSuccess: (lines) => {
      const tpl = templates.find((t) => t.id === selectedTemplateId);
      if (tpl) {
        setSeries(tpl.defaultSeries);
        if (!description.trim() && tpl.description) {
          setDescription(tpl.name);
        }
      }
      setTransactions(lines);
      setValidationError(null);
      queryClient.invalidateQueries({ queryKey: ['templates'] });
    },
  });

  const mutation = useMutation({
    mutationFn: async () => {
      const created = await createVerifierFull({
        series,
        transactionDate,
        description,
        externalReference: externalReference.trim() || null,
        fiscalYearId: activeFy?.id ?? null,
        paperlessDocId: linkedDoc?.id ?? null,
        paperlessDocTitle: linkedDoc?.title ?? null,
        transactions,
      });

      if (localFile) {
        await uploadAttachment(created.verifier.id, localFile);
      }
      if (initialBankRow) {
        await linkBankVerifier(initialBankRow.id, created.verifier.id);
      }
      return created;
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['verifiers'] });
      queryClient.invalidateQueries({ queryKey: ['incomeStatement'] });
      queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
      queryClient.invalidateQueries({ queryKey: ['monthlyOverview'] });
      queryClient.invalidateQueries({ queryKey: ['accountBalances'] });
      queryClient.invalidateQueries({ queryKey: ['paperlessDocuments'] });
      queryClient.invalidateQueries({ queryKey: ['paperlessUnbookedPreview'] });
      setDescription('');
      setExternalReference('');
      setTemplateAmount('');
      setTransactions([]);
      setLocalFile(null);
      setAutofillInfo(null);
      if (!initialPaperlessDoc) setLinkedDoc(null);
      onSuccess();
    },
  });

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    setValidationError(null);

    if (!description.trim()) {
      setValidationError('Ange en beskrivning för verifikatet.');
      return;
    }
    if (transactions.length < 2) {
      setValidationError('Lägg till minst två konteringsrader (eller använd en mall).');
      return;
    }
    if (transactions.some((t) => !t.accountId)) {
      setValidationError('Alla rader måste ha ett valt BAS-konto.');
      return;
    }
    const balanceOre = transactions.reduce((sum, t) => {
      const val = parseFloat(t.amount.replace(',', '.'));
      return sum + (isFinite(val) ? Math.round(val * 100) : 0);
    }, 0);
    if (balanceOre !== 0) {
      setValidationError(
        `Debet och kredit balanserar inte (differens ${(balanceOre / 100).toFixed(2)} SEK).`,
      );
      return;
    }
    mutation.mutate();
  };

  const selectedTemplate = templates.find((t) => t.id === selectedTemplateId);

  return (
    <form onSubmit={handleSubmit} className="space-y-5">
      {/* Paperless Smart Autofill Banner */}
      {linkedDoc && (
        <div
          className={clsx(
            'rounded-xl px-4 py-3 border text-xs flex items-center justify-between gap-3',
            autofillInfo?.confidence === 'high'
              ? 'bg-emerald-500/10 border-emerald-500/25 text-emerald-200'
              : 'bg-blue-500/10 border-blue-500/25 text-blue-200',
          )}
        >
          <div className="flex items-start gap-2.5 min-w-0">
            {autofillLoading ? (
              <Loader2 size={15} className="animate-spin shrink-0 mt-0.5 text-blue-400" />
            ) : (
              <Wand2 size={15} className="shrink-0 mt-0.5 text-emerald-400" />
            )}
            <div className="min-w-0">
              <div className="font-semibold">
                {autofillLoading
                  ? 'Läser OCR från Paperless-ngx och matchar mallar...'
                  : 'Smart autofyllning (Paperless-ngx OCR + mallar)'}
              </div>
              {autofillInfo && !autofillLoading && (
                <div className="opacity-90 mt-0.5">{autofillInfo.matchReason}</div>
              )}
            </div>
          </div>

          <button
            type="button"
            disabled={autofillLoading}
            onClick={() => runPaperlessAutofill(linkedDoc.id)}
            className="px-2.5 py-1 bg-zinc-900/70 hover:bg-zinc-800 border border-zinc-700 rounded-lg text-[11px] font-medium shrink-0"
          >
            Autofyll igen
          </button>
        </div>
      )}

      {/* Header fields */}
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
        <div>
          <label className="block text-[11px] font-semibold text-zinc-400 uppercase tracking-wider mb-1.5">
            Serie
          </label>
          <select
            value={series}
            onChange={(e) => setSeries(e.target.value)}
            className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white focus:outline-none focus:border-blue-500"
          >
            <option value="A">A — Allmän</option>
            <option value="KI">KI — Leverantör</option>
            <option value="KU">KU — Kundfaktura</option>
            <option value="B">B — Bank</option>
          </select>
          {nextNumber !== undefined && (
            <p className="mt-1 text-[11px] text-zinc-500">
              Nästa nr: <span className="font-mono text-blue-400">{series}{nextNumber}</span>
            </p>
          )}
        </div>

        <div>
          <label className="block text-[11px] font-semibold text-zinc-400 uppercase tracking-wider mb-1.5">
            Bokföringsdatum
          </label>
          <input
            type="date"
            value={transactionDate}
            onChange={(e) => setTransactionDate(e.target.value)}
            required
            className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white focus:outline-none focus:border-blue-500 [color-scheme:dark]"
          />
        </div>

        <div>
          <label className="block text-[11px] font-semibold text-zinc-400 uppercase tracking-wider mb-1.5">
            Extern ref <span className="text-zinc-600 normal-case">(valfri)</span>
          </label>
          <input
            type="text"
            value={externalReference}
            onChange={(e) => setExternalReference(e.target.value)}
            placeholder="Fakturanr / kvittonr"
            className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500"
          />
        </div>
      </div>

      <div>
        <label className="block text-[11px] font-semibold text-zinc-400 uppercase tracking-wider mb-1.5">
          Beskrivning (verifikationstext)
        </label>
        <input
          type="text"
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          placeholder="t.ex. Inköp verktyg Bauhaus, Drivmedel Circle K..."
          required
          className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500"
        />
      </div>

      {/* Saved Custom Templates Selector */}
      <div className="p-4 rounded-xl bg-blue-500/5 border border-blue-500/20 space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-semibold text-blue-400 uppercase tracking-wider">
            <Sparkles size={14} />
            Bokföringsmall
          </div>
          <span className="text-[11px] text-zinc-500">
            Sorterade efter dina mest använda mallar
          </span>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-12 gap-2.5">
          <select
            value={selectedTemplateId}
            onChange={(e) => setSelectedTemplateId(Number(e.target.value))}
            className="sm:col-span-6 px-3 py-2 bg-zinc-900 border border-zinc-700 rounded-lg text-xs text-white focus:outline-none focus:border-blue-500"
          >
            {templates.map((t) => (
              <option key={t.id} value={t.id}>
                {t.name}
              </option>
            ))}
          </select>

          <input
            type="number"
            step="0.01"
            min="0"
            value={templateAmount}
            onChange={(e) => setTemplateAmount(e.target.value)}
            placeholder="Totalbelopp (SEK)"
            className="sm:col-span-3 px-3 py-2 bg-zinc-900 border border-zinc-700 rounded-lg text-xs text-right font-mono text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500"
          />

          <button
            type="button"
            onClick={() => applyTemplateMutation.mutate()}
            disabled={!selectedTemplateId || applyTemplateMutation.isPending}
            className="sm:col-span-3 px-3 py-2 bg-blue-600 hover:bg-blue-500 disabled:opacity-40 text-white rounded-lg text-xs font-semibold transition-colors"
          >
            {applyTemplateMutation.isPending ? 'Beräknar...' : 'Använd mall'}
          </button>
        </div>

        {selectedTemplate?.description && (
          <p className="text-[11px] text-zinc-500">{selectedTemplate.description}</p>
        )}
      </div>

      {/* Transaction Rows */}
      <div>
        <label className="block text-[11px] font-semibold text-zinc-400 uppercase tracking-wider mb-2">
          Kontering
        </label>
        <TransactionEntry
          accounts={accounts}
          transactions={transactions}
          onTransactionsChange={setTransactions}
        />
      </div>

      {/* Underlag: Paperless-ngx Link & Local Upload */}
      {!embedded && (
        <div className="p-4 rounded-xl bg-zinc-800/40 border border-zinc-800 space-y-3">
          <div className="text-[11px] font-semibold text-zinc-400 uppercase tracking-wider">
            Underlag / Kvitto
          </div>
          <div className="flex flex-wrap items-center gap-3">
            {linkedDoc ? (
              <div className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-emerald-500/10 border border-emerald-500/20 text-emerald-300 text-xs">
                <Receipt size={14} />
                <span>
                  Paperless #{linkedDoc.id}: {linkedDoc.title}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    setLinkedDoc(null);
                    setAutofillInfo(null);
                  }}
                  className="hover:text-white ml-1"
                >
                  <X size={13} />
                </button>
              </div>
            ) : paperlessStatus?.connected ? (
              <button
                type="button"
                onClick={() => setShowPaperlessPicker(true)}
                className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 text-xs text-zinc-200 transition-colors"
              >
                <Receipt size={14} className="text-emerald-400" />
                Koppla & autofyll från Paperless-ngx
              </button>
            ) : null}

            <label className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 text-xs text-zinc-200 cursor-pointer transition-colors">
              <Paperclip size={14} className="text-blue-400" />
              <span>{localFile ? localFile.name : 'Ladda upp fil (PDF/bild)'}</span>
              <input
                type="file"
                accept=".pdf,.png,.jpg,.jpeg,.webp"
                className="hidden"
                onChange={(e) => setLocalFile(e.target.files?.[0] || null)}
              />
            </label>
          </div>
        </div>
      )}

      {(validationError || mutation.isError) && (
        <div className="bg-red-500/10 border border-red-500/20 rounded-xl p-3.5 flex items-start gap-2.5 text-sm text-red-300">
          <AlertCircle size={17} className="text-red-400 shrink-0 mt-0.5" />
          <span>{validationError || String(mutation.error)}</span>
        </div>
      )}

      {/* Submit Row */}
      <div className="flex items-center justify-end gap-3 pt-2">
        {onCancel && (
          <button
            type="button"
            onClick={onCancel}
            disabled={mutation.isPending}
            className="px-4 py-2.5 bg-zinc-800 hover:bg-zinc-700 text-zinc-300 rounded-xl text-sm font-medium transition-colors"
          >
            Avbryt
          </button>
        )}
        <button
          type="submit"
          disabled={mutation.isPending || activeFy?.isClosed}
          className={clsx(
            'px-5 py-2.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl text-sm font-semibold shadow-lg shadow-emerald-600/20 transition-all flex items-center gap-2 disabled:opacity-50',
            embedded && 'w-full justify-center',
          )}
        >
          {mutation.isPending ? (
            <>
              <Loader2 size={16} className="animate-spin" />
              <span>Bokför...</span>
            </>
          ) : (
            <>
              <Check size={16} />
              <span>Bokför verifikat</span>
            </>
          )}
        </button>
      </div>

      {/* Paperless Picker Modal */}
      {showPaperlessPicker && (
        <div className="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4 z-[70]">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-xl w-full max-h-[75vh] flex flex-col overflow-hidden">
            <div className="p-4 border-b border-zinc-800 flex items-center justify-between">
              <h3 className="font-semibold text-white">Välj kvitto från Paperless-ngx</h3>
              <button
                type="button"
                onClick={() => setShowPaperlessPicker(false)}
                className="text-zinc-400 hover:text-white"
              >
                <X size={18} />
              </button>
            </div>
            <div className="p-3 border-b border-zinc-800">
              <div className="relative">
                <Search
                  size={15}
                  className="absolute left-3 top-1/2 -translate-y-1/2 text-zinc-500"
                />
                <input
                  type="text"
                  value={paperlessSearch}
                  onChange={(e) => setPaperlessSearch(e.target.value)}
                  placeholder="Sök i Paperless-ngx..."
                  className="w-full pl-9 pr-3 py-2 bg-zinc-800 border border-zinc-700 rounded-lg text-sm text-white"
                />
              </div>
            </div>
            <div className="flex-1 overflow-y-auto divide-y divide-zinc-800">
              {paperlessDocs?.results.map((doc) => (
                <button
                  key={doc.id}
                  type="button"
                  onClick={() => {
                    setLinkedDoc({ id: doc.id, title: doc.title });
                    setShowPaperlessPicker(false);
                    runPaperlessAutofill(doc.id);
                  }}
                  className="w-full px-4 py-3 text-left hover:bg-zinc-800 transition-colors flex items-center justify-between gap-3"
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <img
                      src={paperlessThumbUrl(doc.id)}
                      alt=""
                      className="w-10 h-12 object-cover rounded-lg bg-zinc-950 border border-zinc-800 shrink-0"
                    />
                    <div className="min-w-0">
                      <div className="text-sm font-medium text-zinc-100 truncate">{doc.title}</div>
                      <div className="text-xs text-zinc-500 mt-0.5">
                        #{doc.id} · {doc.createdDate}
                        {doc.correspondentName ? ` · ${doc.correspondentName}` : ''}
                      </div>
                    </div>
                  </div>
                  {doc.bookedVerifier && (
                    <span className="text-[11px] px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 shrink-0">
                      {doc.bookedVerifier.series}
                      {doc.bookedVerifier.number}
                    </span>
                  )}
                </button>
              ))}
            </div>
          </div>
        </div>
      )}
    </form>
  );
}

interface CreateVerifierModalProps {
  isOpen: boolean;
  onClose: () => void;
  initialBankRow?: BankTransactionView | null;
}

export default function CreateVerifierModal({
  isOpen,
  onClose,
  initialBankRow,
}: CreateVerifierModalProps) {
  const [preview, setPreview] = useState<AttachmentPreview | null>(null);
  const [showPreview, setShowPreview] = useState(true);

  useEffect(() => {
    if (!isOpen) {
      setPreview(null);
      setShowPreview(true);
    }
  }, [isOpen]);

  if (!isOpen) return null;

  const splitActive = !!preview && showPreview;

  return (
    <div className="fixed inset-0 bg-zinc-950/80 backdrop-blur-sm flex items-center justify-center z-50 p-4">
      <div
        className={clsx(
          'bg-zinc-900 rounded-2xl border border-zinc-800 shadow-2xl w-full flex flex-col max-h-[92vh] transition-all',
          splitActive ? 'max-w-6xl' : 'max-w-3xl',
        )}
      >
        <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between gap-4">
          <div>
            <h2 className="text-lg font-bold text-white">Nytt verifikat</h2>
            <p className="text-xs text-zinc-400">
              Välj en av dina sparade mallar, autofyll från Paperless-ngx eller kontera manuellt
            </p>
          </div>
          <div className="flex items-center gap-2">
            {preview && (
              <button
                type="button"
                onClick={() => setShowPreview((v) => !v)}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 text-xs text-zinc-200"
              >
                {showPreview ? <EyeOff size={14} /> : <Eye size={14} />}
                {showPreview ? 'Dölj underlag' : 'Visa underlag'}
              </button>
            )}
            <button
              type="button"
              onClick={onClose}
              className="text-zinc-400 hover:text-white p-1.5 hover:bg-zinc-800 rounded-lg"
            >
              <X size={20} />
            </button>
          </div>
        </div>

        <div
          className={clsx(
            'flex-1 overflow-hidden',
            splitActive ? 'grid grid-cols-1 lg:grid-cols-2 divide-y lg:divide-y-0 lg:divide-x divide-zinc-800' : 'flex flex-col',
          )}
        >
          {splitActive && preview && (
            <div className="flex flex-col bg-zinc-950 min-h-[320px] lg:min-h-0">
              <div className="px-4 py-2.5 border-b border-zinc-800 flex items-center justify-between gap-2 bg-zinc-900/60">
                <span className="text-xs font-medium text-zinc-300 truncate">{preview.title}</span>
                <a
                  href={preview.url}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-xs text-blue-400 hover:text-blue-300 shrink-0"
                >
                  Öppna <ExternalLink size={12} />
                </a>
              </div>
              <div className="flex-1 overflow-auto flex items-center justify-center p-2">
                {preview.isImage ? (
                  <img
                    src={preview.url}
                    alt={preview.title}
                    className="max-w-full max-h-full object-contain rounded-lg"
                  />
                ) : (
                  <iframe
                    src={preview.url}
                    title={preview.title}
                    className="w-full h-full min-h-[500px] rounded-lg border-0 bg-white"
                  />
                )}
              </div>
            </div>
          )}

          <div className="flex-1 overflow-y-auto p-6">
            <VerifierBookingForm
              initialBankRow={initialBankRow}
              onSuccess={onClose}
              onCancel={onClose}
              onPreviewChange={setPreview}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
