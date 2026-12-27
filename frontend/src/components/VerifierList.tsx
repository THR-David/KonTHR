import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { getActiveFiscalYear, getVerifiers } from '../api/client';
import type { VerifierSummary } from '../types/models';
import CreateVerifierModal from './CreateVerifierModal';
import VerifierDetailsModal from './VerifierDetailsModal';
import TemplatesManager from './TemplatesManager';
import { formatSEK } from '../utils/templates';
import {
  Plus,
  Search,
  FileText,
  Receipt,
  Paperclip,
  Lock,
  RotateCcw,
  AlertTriangle,
} from 'lucide-react';

export default function VerifierList() {
  const [view, setView] = useState<'list' | 'templates'>('list');
  const [isCreateModalOpen, setIsCreateModalOpen] = useState(false);
  const [selectedVerifier, setSelectedVerifier] = useState<VerifierSummary | null>(null);
  const [searchTerm, setSearchTerm] = useState('');
  const [seriesFilter, setSeriesFilter] = useState('');
  const [fromDate, setFromDate] = useState('');
  const [toDate, setToDate] = useState('');

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const {
    data: verifiers = [],
    isLoading,
    isError,
    error,
    refetch,
  } = useQuery({
    queryKey: ['verifiers', activeFy?.id, seriesFilter, fromDate, toDate, searchTerm],
    queryFn: () =>
      getVerifiers({
        fiscalYearId: activeFy?.id,
        series: seriesFilter || undefined,
        fromDate: fromDate || undefined,
        toDate: toDate || undefined,
        search: searchTerm || undefined,
      }),
  });

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div className="flex items-center gap-3">
          <div className="p-2.5 bg-zinc-900 rounded-xl text-blue-400 border border-zinc-800">
            <FileText size={20} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-white tracking-tight">Verifikationslista</h1>
            <p className="text-xs text-zinc-400">
              {verifiers.length} verifikationer
              {activeFy ? ` i ${activeFy.description}` : ''}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <div className="inline-flex bg-zinc-900 border border-zinc-800 rounded-xl p-1">
            <button
              onClick={() => setView('list')}
              className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                view === 'list' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Verifikat
            </button>
            <button
              onClick={() => setView('templates')}
              className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                view === 'templates' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Bokföringsmallar
            </button>
          </div>

          <button
            onClick={() => setIsCreateModalOpen(true)}
            disabled={activeFy?.isClosed}
            className="flex items-center gap-2 px-4 py-2 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded-xl font-semibold text-sm shadow-lg shadow-emerald-900/20 transition-all"
          >
            <Plus size={16} />
            <span>Skapa nytt verifikat</span>
          </button>
        </div>
      </div>

      {view === 'templates' ? (
        <TemplatesManager />
      ) : (
        <>

      {/* Filter Toolbar */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-4 grid grid-cols-1 md:grid-cols-12 gap-3">
        <div className="md:col-span-5 relative">
          <Search
            size={15}
            className="absolute left-3 top-1/2 -translate-y-1/2 text-zinc-500"
          />
          <input
            type="text"
            placeholder="Sök beskrivning, ver.nr eller referens..."
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            className="w-full bg-zinc-800 border border-zinc-700 rounded-xl pl-9 pr-3 py-2 text-sm text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500"
          />
        </div>

        <select
          value={seriesFilter}
          onChange={(e) => setSeriesFilter(e.target.value)}
          className="md:col-span-2 bg-zinc-800 border border-zinc-700 rounded-xl px-3 py-2 text-sm text-zinc-200 focus:outline-none focus:border-blue-500"
        >
          <option value="">Alla serier</option>
          <option value="A">Serie A</option>
          <option value="B">Serie B</option>
          <option value="KI">Serie KI</option>
          <option value="KU">Serie KU</option>
        </select>

        <input
          type="date"
          value={fromDate}
          onChange={(e) => setFromDate(e.target.value)}
          aria-label="Från datum"
          className="md:col-span-2 bg-zinc-800 border border-zinc-700 rounded-xl px-3 py-2 text-xs text-zinc-200 [color-scheme:dark]"
        />

        <input
          type="date"
          value={toDate}
          onChange={(e) => setToDate(e.target.value)}
          aria-label="Till datum"
          className="md:col-span-2 bg-zinc-800 border border-zinc-700 rounded-xl px-3 py-2 text-xs text-zinc-200 [color-scheme:dark]"
        />

        {(seriesFilter || fromDate || toDate || searchTerm) && (
          <button
            onClick={() => {
              setSearchTerm('');
              setSeriesFilter('');
              setFromDate('');
              setToDate('');
            }}
            className="md:col-span-1 text-xs text-zinc-400 hover:text-white bg-zinc-800 hover:bg-zinc-700 rounded-xl px-2 py-2"
          >
            Rensa
          </button>
        )}
      </div>

      {/* Table */}
      {isLoading ? (
        <div className="py-16 text-center text-zinc-500 text-sm">Laddar verifikat...</div>
      ) : isError ? (
        <div className="bg-red-500/10 border border-red-500/20 rounded-2xl p-6 text-center space-y-3">
          <div className="text-red-400 text-sm">{String(error)}</div>
          <button
            onClick={() => refetch()}
            className="px-4 py-2 bg-zinc-800 text-white rounded-xl text-xs"
          >
            Försök igen
          </button>
        </div>
      ) : verifiers.length === 0 ? (
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-14 text-center space-y-3">
          <FileText size={32} className="mx-auto text-zinc-600" />
          <h3 className="text-base font-semibold text-white">Inga verifikat hittades</h3>
          <p className="text-xs text-zinc-500">
            Skapa ett nytt verifikat, bokför från Paperless-ngx eller importera en SIE4-fil.
          </p>
        </div>
      ) : (
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="border-b border-zinc-800 text-[11px] font-semibold text-zinc-500 uppercase tracking-wider bg-zinc-900/80">
                  <th className="px-5 py-3.5 w-24">Ver.nr</th>
                  <th className="px-4 py-3.5 w-32">Datum</th>
                  <th className="px-4 py-3.5">Beskrivning</th>
                  <th className="px-4 py-3.5 w-36">Underlag</th>
                  <th className="px-5 py-3.5 w-40 text-right">Belopp</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-800/60">
                {verifiers.map((v) => (
                  <tr
                    key={v.id}
                    onClick={() => setSelectedVerifier(v)}
                    className="group hover:bg-zinc-800/40 transition-colors cursor-pointer"
                  >
                    <td className="px-5 py-3.5 whitespace-nowrap">
                      <span className="font-mono font-bold text-blue-400 group-hover:text-blue-300">
                        {v.series}
                        {v.number}
                      </span>
                    </td>
                    <td className="px-4 py-3.5 whitespace-nowrap text-xs font-mono text-zinc-400">
                      {v.transactionDate}
                    </td>
                    <td className="px-4 py-3.5 text-sm text-zinc-200 font-medium">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span>{v.description}</span>
                        {v.correctedById && (
                          <span className="inline-flex items-center gap-1 text-[10px] px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-400 border border-amber-500/20">
                            <RotateCcw size={10} /> Rättad
                          </span>
                        )}
                        {v.isLocked && !v.correctedById && (
                          <span title="Låst verifikat" className="text-zinc-500">
                            <Lock size={12} />
                          </span>
                        )}
                        {!v.balanced && (
                          <span
                            title="Obalanserat verifikat"
                            className="inline-flex items-center gap-1 text-[10px] px-1.5 py-0.5 rounded bg-red-500/15 text-red-400"
                          >
                            <AlertTriangle size={10} /> Obalans
                          </span>
                        )}
                      </div>
                      {v.externalReference && (
                        <div className="text-[11px] text-zinc-500 mt-0.5">
                          Ref: {v.externalReference}
                        </div>
                      )}
                    </td>
                    <td className="px-4 py-3.5 whitespace-nowrap">
                      <div className="flex items-center gap-1.5">
                        {v.paperlessDocId && (
                          <span
                            title={v.paperlessDocTitle || `Paperless #${v.paperlessDocId}`}
                            className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] bg-emerald-500/10 text-emerald-400 border border-emerald-500/20"
                          >
                            <Receipt size={11} /> #{v.paperlessDocId}
                          </span>
                        )}
                        {v.attachmentCount > 0 && (
                          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] bg-blue-500/10 text-blue-400 border border-blue-500/20">
                            <Paperclip size={11} /> {v.attachmentCount}
                          </span>
                        )}
                        {!v.paperlessDocId && v.attachmentCount === 0 && (
                          <span className="text-zinc-600 text-xs">—</span>
                        )}
                      </div>
                    </td>
                    <td className="px-5 py-3.5 whitespace-nowrap text-right font-mono text-sm text-zinc-200">
                      {formatSEK(v.totalAmount)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
        </>
      )}

      <CreateVerifierModal
        isOpen={isCreateModalOpen}
        onClose={() => setIsCreateModalOpen(false)}
      />

      {selectedVerifier && (
        <VerifierDetailsModal
          isOpen={!!selectedVerifier}
          onClose={() => setSelectedVerifier(null)}
          verifier={selectedVerifier}
        />
      )}
    </div>
  );
}
