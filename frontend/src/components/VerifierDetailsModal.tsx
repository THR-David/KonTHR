import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  attachmentFileUrl,
  createTemplateFromVerifier,
  deleteAttachment,
  getAccounts,
  getAttachments,
  getTransactionsByVerifier,
  paperlessPreviewUrl,
  reverseVerifier,
  uploadAttachment,
} from '../api/client';
import type { Verifier } from '../types/models';
import { formatSEK } from '../utils/templates';
import {
  X,
  Calendar,
  Hash,
  Loader2,
  Receipt,
  Paperclip,
  RotateCcw,
  Trash2,
  Upload,
  Lock,
  BookmarkPlus,
  CheckCircle2,
} from 'lucide-react';

interface VerifierDetailsModalProps {
  isOpen: boolean;
  onClose: () => void;
  verifier: Verifier | null;
}

export default function VerifierDetailsModal({
  isOpen,
  onClose,
  verifier,
}: VerifierDetailsModalProps) {
  const queryClient = useQueryClient();
  const [showPreview, setShowPreview] = useState(!!verifier?.paperlessDocId);
  const [previewAttachmentId, setPreviewAttachmentId] = useState<number | null>(null);
  const [stornoError, setStornoError] = useState<string | null>(null);
  const [savedTemplateNotice, setSavedTemplateNotice] = useState<string | null>(null);

  const { data: transactions = [], isLoading: isLoadingTransactions } = useQuery({
    queryKey: ['transactions', verifier?.id],
    queryFn: () => (verifier ? getTransactionsByVerifier(verifier.id) : Promise.resolve([])),
    enabled: !!verifier && isOpen,
  });

  const { data: accounts = [] } = useQuery({
    queryKey: ['accounts'],
    queryFn: () => getAccounts(true),
  });

  const { data: attachments = [] } = useQuery({
    queryKey: ['attachments', verifier?.id],
    queryFn: () => (verifier ? getAttachments(verifier.id) : Promise.resolve([])),
    enabled: !!verifier && isOpen,
  });

  const uploadMutation = useMutation({
    mutationFn: (file: File) => uploadAttachment(verifier!.id, file),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['attachments', verifier?.id] });
      queryClient.invalidateQueries({ queryKey: ['verifiers'] });
    },
  });

  const deleteAttMutation = useMutation({
    mutationFn: deleteAttachment,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['attachments', verifier?.id] });
      queryClient.invalidateQueries({ queryKey: ['verifiers'] });
    },
  });

  const reverseMutation = useMutation({
    mutationFn: (reason?: string) => reverseVerifier(verifier!.id, reason),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['verifiers'] });
      queryClient.invalidateQueries({ queryKey: ['incomeStatement'] });
      queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
      queryClient.invalidateQueries({ queryKey: ['accountBalances'] });
      onClose();
    },
    onError: (err) => setStornoError(String(err)),
  });

  const saveTemplateMutation = useMutation({
    mutationFn: (payload: { name: string; matchKeywords: string }) =>
      createTemplateFromVerifier(verifier!.id, {
        name: payload.name,
        matchKeywords: payload.matchKeywords,
        keepFixedAmounts: false,
      }),
    onSuccess: (tpl) => {
      queryClient.invalidateQueries({ queryKey: ['templates'] });
      setSavedTemplateNotice(`Mallen "${tpl.name}" sparades! Den finns nu under Mallar och Nytt verifikat.`);
    },
    onError: (err) => setStornoError(String(err)),
  });

  const handleSaveAsTemplate = () => {
    const name = prompt('Namn på bokföringsmallen:', verifier?.description || '');
    if (!name || !name.trim()) return;
    const kw =
      prompt(
        'Valfria Paperless-ngx nyckelord (kommaseparerade, t.ex. leverantörsnamn) för automatisk autofyllning:',
        '',
      ) || '';
    saveTemplateMutation.mutate({ name: name.trim(), matchKeywords: kw.trim() });
  };

  if (!isOpen || !verifier) return null;

  const totalDebit = transactions.reduce((sum, t) => {
    const amount = Number(t.amount);
    return amount > 0 ? sum + amount : sum;
  }, 0);

  const totalCredit = transactions.reduce((sum, t) => {
    const amount = Number(t.amount);
    return amount < 0 ? sum + Math.abs(amount) : sum;
  }, 0);

  const getAccount = (id: number) => accounts.find((a) => a.id === id);

  const handleStorno = () => {
    const reason = prompt(
      `Skapa rättelseverifikat (storno) för ${verifier.series}${verifier.number}?\nAnge orsak (valfritt):`,
    );
    if (reason === null) return;
    reverseMutation.mutate(reason);
  };

  return (
    <div className="fixed inset-0 bg-zinc-950/85 backdrop-blur-sm flex items-center justify-center z-50 p-4">
      <div className="bg-zinc-900 rounded-2xl border border-zinc-800 shadow-2xl max-w-5xl w-full flex flex-col max-h-[92vh]">
        {/* Header */}
        <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3.5 min-w-0">
            <div className="h-10 px-3 rounded-xl bg-blue-600/15 border border-blue-500/20 flex items-center justify-center text-blue-400 font-bold font-mono shrink-0">
              {verifier.series}
              {verifier.number}
            </div>
            <div className="min-w-0">
              <h2 className="text-lg font-bold text-white truncate">{verifier.description}</h2>
              <div className="flex flex-wrap items-center gap-3 text-xs text-zinc-400 mt-0.5">
                <span className="flex items-center gap-1">
                  <Calendar size={12} /> {verifier.transactionDate}
                </span>
                {verifier.externalReference && (
                  <span className="flex items-center gap-1">
                    <Hash size={12} /> {verifier.externalReference}
                  </span>
                )}
                {verifier.isLocked && (
                  <span className="flex items-center gap-1 text-amber-400">
                    <Lock size={12} /> Låst
                  </span>
                )}
              </div>
            </div>
          </div>

          <button
            onClick={onClose}
            className="text-zinc-400 hover:text-white p-2 hover:bg-zinc-800 rounded-lg shrink-0"
          >
            <X size={20} />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-6">
          {/* Accounting Rows */}
          <div>
            <h3 className="text-xs font-semibold text-zinc-400 uppercase tracking-wider mb-3">
              Konteringsrader
            </h3>
            <div className="border border-zinc-800 rounded-xl overflow-hidden bg-zinc-950/50">
              <table className="w-full text-left">
                <thead>
                  <tr className="bg-zinc-800/50 border-b border-zinc-800 text-[11px] font-semibold text-zinc-400 uppercase tracking-wider">
                    <th className="px-4 py-2.5">Konto</th>
                    <th className="px-4 py-2.5">Text</th>
                    <th className="px-4 py-2.5 text-right w-32">Debet</th>
                    <th className="px-4 py-2.5 text-right w-32">Kredit</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/70">
                  {isLoadingTransactions ? (
                    <tr>
                      <td colSpan={4} className="px-4 py-8 text-center text-zinc-500 text-sm">
                        <Loader2 className="animate-spin inline mr-2" size={15} /> Laddar...
                      </td>
                    </tr>
                  ) : (
                    transactions.map((t) => {
                      const acc = getAccount(t.accountId);
                      const amount = Number(t.amount);
                      const isDebit = amount > 0;
                      return (
                        <tr key={t.id} className="hover:bg-zinc-800/20">
                          <td className="px-4 py-2.5">
                            <span className="font-mono text-blue-400 font-semibold mr-2 text-sm">
                              {acc?.accountNumber ?? '—'}
                            </span>
                            <span className="text-sm text-zinc-200">
                              {acc?.name ?? 'Okänt konto'}
                            </span>
                          </td>
                          <td className="px-4 py-2.5 text-xs text-zinc-400">
                            {t.description || '—'}
                          </td>
                          <td className="px-4 py-2.5 text-right font-mono text-sm text-zinc-200">
                            {isDebit ? formatSEK(amount) : ''}
                          </td>
                          <td className="px-4 py-2.5 text-right font-mono text-sm text-zinc-200">
                            {!isDebit ? formatSEK(Math.abs(amount)) : ''}
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
                <tfoot className="bg-zinc-800/40 border-t border-zinc-700 font-semibold text-sm">
                  <tr>
                    <td colSpan={2} className="px-4 py-2.5 text-right text-zinc-400">
                      Totalt
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-emerald-400">
                      {formatSEK(totalDebit)}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-emerald-400">
                      {formatSEK(totalCredit)}
                    </td>
                  </tr>
                </tfoot>
              </table>
            </div>
          </div>

          {/* Paperless-ngx Linked Document Preview */}
          {verifier.paperlessDocId && (
            <div className="border border-zinc-800 rounded-xl overflow-hidden bg-zinc-950/60">
              <div className="px-4 py-3 bg-zinc-800/40 border-b border-zinc-800 flex items-center justify-between">
                <div className="flex items-center gap-2 text-sm font-medium text-emerald-300">
                  <Receipt size={16} />
                  <span>
                    Paperless-ngx #{verifier.paperlessDocId}
                    {verifier.paperlessDocTitle ? ` — ${verifier.paperlessDocTitle}` : ''}
                  </span>
                </div>
                <button
                  onClick={() => setShowPreview((p) => !p)}
                  className="text-xs text-blue-400 hover:text-blue-300 font-medium"
                >
                  {showPreview ? 'Dölj förhandsgranskning' : 'Visa förhandsgranskning'}
                </button>
              </div>
              {showPreview && (
                <iframe
                  src={paperlessPreviewUrl(verifier.paperlessDocId)}
                  title="Paperless förhandsgranskning"
                  className="w-full h-[460px] bg-zinc-950"
                />
              )}
            </div>
          )}

          {/* Local Attachments */}
          <div className="border border-zinc-800 rounded-xl p-4 bg-zinc-950/40 space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-semibold text-zinc-400 uppercase tracking-wider flex items-center gap-1.5">
                <Paperclip size={13} /> Lokala bilagor ({attachments.length})
              </h3>
              <label className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-lg text-xs text-zinc-200 cursor-pointer">
                <Upload size={13} />
                {uploadMutation.isPending ? 'Laddar upp...' : 'Ladda upp bilaga'}
                <input
                  type="file"
                  accept=".pdf,.png,.jpg,.jpeg,.webp"
                  className="hidden"
                  onChange={(e) => {
                    const f = e.target.files?.[0];
                    if (f) uploadMutation.mutate(f);
                  }}
                />
              </label>
            </div>

            {attachments.length > 0 && (
              <div className="space-y-3">
                <div className="divide-y divide-zinc-800">
                  {attachments.map((att) => {
                    const isSelected =
                      previewAttachmentId === att.id ||
                      (previewAttachmentId === null && attachments[0]?.id === att.id && !verifier.paperlessDocId);
                    return (
                      <div key={att.id} className="py-2 flex items-center justify-between gap-2 text-xs">
                        <button
                          type="button"
                          onClick={() =>
                            setPreviewAttachmentId(isSelected ? -1 : att.id)
                          }
                          className={`text-left font-medium transition-colors truncate ${
                            isSelected ? 'text-emerald-400' : 'text-blue-400 hover:underline'
                          }`}
                        >
                          {att.filename} ({Math.round(att.sizeBytes / 1024)} KB) —{' '}
                          {isSelected ? 'Dölj' : 'Förhandsgranska'}
                        </button>
                        <div className="flex items-center gap-2 shrink-0">
                          <a
                            href={attachmentFileUrl(att.id)}
                            target="_blank"
                            rel="noreferrer"
                            className="text-zinc-400 hover:text-white"
                          >
                            Öppna
                          </a>
                          <button
                            type="button"
                            onClick={() => deleteAttMutation.mutate(att.id)}
                            className="text-zinc-500 hover:text-red-400 p-1"
                          >
                            <Trash2 size={14} />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>

                {(() => {
                  const activeAtt =
                    previewAttachmentId === -1
                      ? null
                      : attachments.find((a) => a.id === previewAttachmentId) ||
                        (!verifier.paperlessDocId ? attachments[0] : null);
                  if (!activeAtt) return null;
                  const isImage = activeAtt.contentType.startsWith('image/');
                  return isImage ? (
                    <img
                      src={attachmentFileUrl(activeAtt.id)}
                      alt={activeAtt.filename}
                      className="w-full max-h-[480px] object-contain rounded-xl border border-zinc-800 bg-zinc-950"
                    />
                  ) : (
                    <iframe
                      src={attachmentFileUrl(activeAtt.id)}
                      title={activeAtt.filename}
                      className="w-full h-[480px] rounded-xl border border-zinc-800 bg-zinc-950"
                    />
                  );
                })()}
              </div>
            )}
          </div>

          {savedTemplateNotice && (
            <div className="text-xs text-emerald-300 bg-emerald-500/10 border border-emerald-500/20 rounded-xl p-3 flex items-center gap-2">
              <CheckCircle2 size={15} /> {savedTemplateNotice}
            </div>
          )}

          {stornoError && (
            <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl p-3">
              {stornoError}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-6 py-4 border-t border-zinc-800 bg-zinc-900/60 flex flex-wrap items-center justify-between gap-3 rounded-b-2xl">
          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={handleSaveAsTemplate}
              disabled={saveTemplateMutation.isPending}
              className="flex items-center gap-2 px-3.5 py-2 bg-blue-500/10 hover:bg-blue-500/20 text-blue-400 border border-blue-500/30 rounded-xl text-xs font-semibold transition-colors"
            >
              <BookmarkPlus size={14} />
              {saveTemplateMutation.isPending ? 'Sparar mall...' : 'Spara som mall'}
            </button>
            {!verifier.correctedById && (
              <button
                onClick={handleStorno}
                disabled={reverseMutation.isPending}
                className="flex items-center gap-2 px-3.5 py-2 bg-amber-500/10 hover:bg-amber-500/20 text-amber-400 border border-amber-500/30 rounded-xl text-xs font-semibold transition-colors"
              >
                <RotateCcw size={14} />
                {reverseMutation.isPending
                  ? 'Skapar rättelse...'
                  : 'Skapa rättelseverifikat (Storno)'}
              </button>
            )}
          </div>

          <button
            onClick={onClose}
            className="px-5 py-2 bg-zinc-800 hover:bg-zinc-700 text-white rounded-xl text-sm font-medium border border-zinc-700"
          >
            Stäng
          </button>
        </div>
      </div>
    </div>
  );
}
