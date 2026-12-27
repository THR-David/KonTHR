import { useRef, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  backupDownloadUrl,
  getFiscalYears,
  importSieFile,
  restoreBackupFile,
  sieExportUrl,
} from '../api/client';
import type { BackupRestoreSummary, SieImportSummary } from '../types/models';
import {
  Upload,
  Download,
  Database,
  CheckCircle2,
  AlertCircle,
  FileCode2,
  RotateCcw,
} from 'lucide-react';

export default function SieImport() {
  const queryClient = useQueryClient();
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [importResult, setImportResult] = useState<SieImportSummary | null>(null);
  const [exportFyId, setExportFyId] = useState<string>('');
  const fileInputRef = useRef<HTMLInputElement>(null);

  const [backupFile, setBackupFile] = useState<File | null>(null);
  const [restoreResult, setRestoreResult] = useState<BackupRestoreSummary | null>(null);
  const backupInputRef = useRef<HTMLInputElement>(null);

  const restoreMutation = useMutation({
    mutationFn: restoreBackupFile,
    onSuccess: (summary) => {
      setRestoreResult(summary);
      setBackupFile(null);
      queryClient.invalidateQueries();
    },
  });

  const { data: fiscalYears = [] } = useQuery({
    queryKey: ['fiscalYears'],
    queryFn: getFiscalYears,
  });

  const activeFy = fiscalYears.find((f) => f.isActive);

  const importMutation = useMutation({
    mutationFn: importSieFile,
    onSuccess: (summary) => {
      setImportResult(summary);
      queryClient.invalidateQueries();
    },
  });

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (file) {
      setSelectedFile(file);
      setImportResult(null);
      importMutation.reset();
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold text-white">SIE4 Import / Export & Säkerhetskopia</h1>
        <p className="text-sm text-zinc-400 mt-1">
          Fullt stöd för svensk SIE4-standard (PC8/CP437 med å, ä, ö, #KONTO, #IB, #UB, #RES, #VER)
        </p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* IMPORT CARD */}
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-5">
          <div className="flex items-center gap-3">
            <div className="p-2.5 rounded-xl bg-blue-500/10 border border-blue-500/20 text-blue-400">
              <Upload size={20} />
            </div>
            <div>
              <h2 className="text-lg font-bold text-white">Importera SIE4-fil</h2>
              <p className="text-xs text-zinc-400">
                Från Fortnox, Visma, Bokio, Dooer, SpeedLedger m.fl. (.se / .si)
              </p>
            </div>
          </div>

          <input
            ref={fileInputRef}
            type="file"
            accept=".se,.si,.sie,.txt"
            onChange={handleFileChange}
            className="hidden"
          />

          <div
            onClick={() => fileInputRef.current?.click()}
            className="border-2 border-dashed border-zinc-700 hover:border-blue-500 rounded-2xl p-8 text-center cursor-pointer transition-colors bg-zinc-950/40"
          >
            <FileCode2 size={32} className="mx-auto text-zinc-500 mb-3" />
            {selectedFile ? (
              <div>
                <p className="text-sm font-semibold text-white">{selectedFile.name}</p>
                <p className="text-xs text-zinc-500 mt-1">
                  {(selectedFile.size / 1024).toFixed(1)} KB — klicka för att byta fil
                </p>
              </div>
            ) : (
              <div>
                <p className="text-sm font-medium text-zinc-200">Klicka för att välja SIE4-fil</p>
                <p className="text-xs text-zinc-500 mt-1">Stöder .se och .si (PC8 och UTF-8)</p>
              </div>
            )}
          </div>

          {selectedFile && (
            <button
              onClick={() => importMutation.mutate(selectedFile)}
              disabled={importMutation.isPending}
              className="w-full py-2.5 bg-blue-600 hover:bg-blue-500 disabled:opacity-50 text-white rounded-xl text-sm font-semibold transition-colors"
            >
              {importMutation.isPending ? 'Importerar SIE4...' : 'Starta import'}
            </button>
          )}

          {importResult && (
            <div className="bg-emerald-500/10 border border-emerald-500/20 rounded-xl p-4 space-y-2 text-xs text-emerald-200">
              <div className="flex items-center gap-2 font-semibold text-emerald-400 text-sm">
                <CheckCircle2 size={16} /> Import slutförd!
              </div>
              <div className="grid grid-cols-2 gap-1.5 pt-1">
                <div>Räkenskapsår: <strong>{importResult.fiscalYearLabel || '—'}</strong></div>
                <div>Nya konton: <strong>{importResult.importedAccounts}</strong></div>
                <div>Ingående balanser (#IB): <strong>{importResult.importedOpeningBalances}</strong></div>
                <div>Verifikat: <strong>{importResult.importedVerifiers}</strong></div>
                <div>Transaktioner: <strong>{importResult.importedTransactions}</strong></div>
                <div>Överhoppade dubbletter: <strong>{importResult.skippedVerifiers}</strong></div>
              </div>
              {importResult.warnings.length > 0 && (
                <div className="pt-2 border-t border-emerald-500/20 text-amber-300">
                  Varningar ({importResult.warnings.length}): {importResult.warnings.slice(0, 3).join('; ')}
                </div>
              )}
            </div>
          )}

          {importMutation.isError && (
            <div className="bg-red-500/10 border border-red-500/20 rounded-xl p-4 flex items-start gap-2.5 text-xs text-red-300">
              <AlertCircle size={16} className="text-red-400 shrink-0" />
              <span>{String(importMutation.error)}</span>
            </div>
          )}
        </div>

        {/* EXPORT & BACKUP CARDS */}
        <div className="space-y-6">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-4">
            <div className="flex items-center gap-3">
              <div className="p-2.5 rounded-xl bg-emerald-500/10 border border-emerald-500/20 text-emerald-400">
                <Download size={20} />
              </div>
              <div>
                <h2 className="text-lg font-bold text-white">Exportera SIE4 (.se)</h2>
                <p className="text-xs text-zinc-400">
                  Standardfil (#SIETYP 4, PC8) för revisor, Skatteverket eller byte av program
                </p>
              </div>
            </div>

            <div>
              <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                Räkenskapsår att exportera
              </label>
              <select
                value={exportFyId || activeFy?.id || ''}
                onChange={(e) => setExportFyId(e.target.value)}
                className="w-full bg-zinc-800 border border-zinc-700 rounded-xl px-3.5 py-2.5 text-sm text-white"
              >
                {fiscalYears.map((fy) => (
                  <option key={fy.id} value={fy.id}>
                    {fy.description} ({fy.startDate} – {fy.endDate})
                  </option>
                ))}
              </select>
            </div>

            <a
              href={sieExportUrl(Number(exportFyId || activeFy?.id || 0) || undefined)}
              className="w-full py-2.5 px-4 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl text-sm font-semibold transition-colors flex items-center justify-center gap-2"
            >
              <Download size={16} />
              Ladda ner SIE4-fil (.se)
            </a>
          </div>

          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-4">
            <div className="flex items-center gap-3">
              <div className="p-2.5 rounded-xl bg-purple-500/10 border border-purple-500/20 text-purple-400">
                <Database size={20} />
              </div>
              <div>
                <h2 className="text-lg font-bold text-white">Komplett säkerhetskopia (.tar.gz)</h2>
                <p className="text-xs text-zinc-400">
                  Innehåller både konsistent SQLite-databas (VACUUM INTO) och alla lokala bilagor/kvitton
                </p>
              </div>
            </div>

            <a
              href={backupDownloadUrl()}
              className="w-full py-2.5 px-4 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 text-white rounded-xl text-sm font-semibold transition-colors flex items-center justify-center gap-2"
            >
              <Database size={16} />
              Ladda ner komplett backup (.tar.gz)
            </a>

            <div className="pt-4 border-t border-zinc-800 space-y-3">
              <div>
                <h3 className="text-sm font-bold text-white flex items-center gap-1.5">
                  <RotateCcw size={14} className="text-amber-400" />
                  Importera / Återställ komplett backup
                </h3>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Ersätter nuvarande databas och bilagor med innehållet från en{' '}
                  <code className="text-zinc-300">.tar.gz</code>-backup (eller{' '}
                  <code className="text-zinc-300">.db</code>-fil). Perfekt vid flytt till ny
                  server/LXC.
                </p>
              </div>

              <input
                ref={backupInputRef}
                type="file"
                accept=".tar.gz,.tgz,.gz,.db"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (f) {
                    setBackupFile(f);
                    setRestoreResult(null);
                    restoreMutation.reset();
                  }
                }}
                className="hidden"
              />

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => backupInputRef.current?.click()}
                  className="flex-1 py-2 px-3 bg-zinc-950/60 hover:bg-zinc-800 border border-dashed border-zinc-700 hover:border-amber-500/60 rounded-xl text-xs text-zinc-300 text-left truncate transition-colors"
                >
                  {backupFile
                    ? `${backupFile.name} (${(backupFile.size / (1024 * 1024)).toFixed(1)} MB)`
                    : 'Välj konthr_backup_*.tar.gz (eller .db)...'}
                </button>

                {backupFile && (
                  <button
                    type="button"
                    disabled={restoreMutation.isPending}
                    onClick={() => {
                      if (
                        confirm(
                          `Återställa backup "${backupFile.name}"? Detta ersätter nuvarande databas och alla bilagor på denna server.`,
                        )
                      ) {
                        restoreMutation.mutate(backupFile);
                      }
                    }}
                    className="px-4 py-2 bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white rounded-xl text-xs font-semibold transition-colors shrink-0"
                  >
                    {restoreMutation.isPending ? 'Återställer...' : 'Återställ backup'}
                  </button>
                )}
              </div>

              {restoreResult && (
                <div className="bg-emerald-500/10 border border-emerald-500/20 rounded-xl p-3.5 text-xs text-emerald-200 space-y-1">
                  <div className="flex items-center gap-2 font-semibold text-emerald-400">
                    <CheckCircle2 size={15} /> Backup återställd!
                  </div>
                  <div>
                    <strong>{restoreResult.fiscalYears}</strong> räkenskapsår,{' '}
                    <strong>{restoreResult.verifiers}</strong> verifikat och{' '}
                    <strong>{restoreResult.attachmentsRestored}</strong> bilagefiler laddades in.
                  </div>
                </div>
              )}

              {restoreMutation.isError && (
                <div className="bg-red-500/10 border border-red-500/20 rounded-xl p-3 flex items-start gap-2 text-xs text-red-300">
                  <AlertCircle size={15} className="text-red-400 shrink-0 mt-0.5" />
                  <span>{String(restoreMutation.error)}</span>
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
