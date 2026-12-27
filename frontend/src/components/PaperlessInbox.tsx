import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import {
  getPaperlessDocuments,
  getPaperlessStatus,
  paperlessPreviewUrl,
  paperlessThumbUrl,
} from '../api/client';
import type { PaperlessDocumentItem } from '../types/models';
import { VerifierBookingForm } from './CreateVerifierModal';
import type { NavSection } from './Layout';
import {
  Receipt,
  Search,
  ExternalLink,
  CheckCircle2,
  Clock,
  RefreshCw,
  Settings,
  ArrowLeft,
  Tag,
} from 'lucide-react';

interface PaperlessInboxProps {
  onNavigate: (section: NavSection) => void;
}

export default function PaperlessInbox({ onNavigate }: PaperlessInboxProps) {
  const [search, setSearch] = useState('');
  const [unbookedOnly, setUnbookedOnly] = useState(true);
  const [selectedTag, setSelectedTag] = useState<string>('');
  const [selectedDoc, setSelectedDoc] = useState<PaperlessDocumentItem | null>(null);

  const { data: status, isLoading: statusLoading } = useQuery({
    queryKey: ['paperlessStatus'],
    queryFn: getPaperlessStatus,
    retry: false,
  });

  const activeTagFilter = selectedTag || status?.inboxTag || undefined;

  const {
    data: docs,
    isLoading: docsLoading,
    refetch,
    isFetching,
  } = useQuery({
    queryKey: ['paperlessDocuments', search, activeTagFilter, unbookedOnly],
    queryFn: () =>
      getPaperlessDocuments({
        query: search || undefined,
        tag: activeTagFilter,
        unbookedOnly,
        page: 1,
      }),
    enabled: !!status?.connected,
  });

  if (statusLoading) {
    return (
      <div className="flex items-center justify-center py-20 text-zinc-400 text-sm">
        Ansluter till Paperless-ngx...
      </div>
    );
  }

  if (!status?.connected) {
    return (
      <div className="max-w-2xl mx-auto mt-10 bg-zinc-900 border border-zinc-800 rounded-2xl p-8 text-center space-y-5">
        <div className="w-14 h-14 mx-auto rounded-2xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center text-emerald-400">
          <Receipt size={28} />
        </div>
        <div>
          <h1 className="text-2xl font-bold text-white">Koppla Paperless-ngx</h1>
          <p className="text-sm text-zinc-400 mt-2 leading-relaxed">
            Skanna dina kvitton och leverantörsfakturor i Paperless-ngx på din Proxmox-server.
            När anslutningen är aktiv visas alla dina kvitton här så att du kan bokföra dem sida
            vid sida med förhandsgranskning och automatisk taggning.
          </p>
        </div>

        {status?.error && (
          <div className="text-xs text-amber-300 bg-amber-500/10 border border-amber-500/20 rounded-xl p-3">
            {status.error}
          </div>
        )}

        <div className="bg-zinc-950/70 border border-zinc-800 rounded-xl p-4 text-left text-xs text-zinc-400 space-y-1.5">
          <div className="font-semibold text-zinc-200">Så här kopplar du på 1 minut:</div>
          <div>1. Öppna Paperless-ngx → Din profil → <strong>API Auth Token</strong>.</div>
          <div>2. Gå till <strong>Inställningar</strong> här i Bokföring-appen.</div>
          <div>3. Fyll i din Paperless URL (t.ex. <code className="text-blue-400">http://192.168.1.50:8000</code>) och API-token.</div>
        </div>

        <button
          onClick={() => onNavigate('inställningar')}
          className="inline-flex items-center gap-2 px-5 py-2.5 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold transition-colors"
        >
          <Settings size={16} />
          Gå till Inställningar
        </button>
      </div>
    );
  }

  // Split-Screen Booking View when a receipt is selected
  if (selectedDoc) {
    return (
      <div className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <button
            onClick={() => setSelectedDoc(null)}
            className="flex items-center gap-2 text-sm text-zinc-400 hover:text-white transition-colors"
          >
            <ArrowLeft size={16} />
            Tillbaka till kvittoinkorgen
          </button>

          <div className="flex items-center gap-3">
            <span className="text-xs text-zinc-400 font-mono">
              Paperless #{selectedDoc.id} · {selectedDoc.createdDate}
            </span>
            <a
              href={selectedDoc.externalUrl}
              target="_blank"
              rel="noreferrer"
              className="flex items-center gap-1.5 px-3 py-1.5 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-lg text-xs text-zinc-200"
            >
              Öppna i Paperless <ExternalLink size={12} />
            </a>
          </div>
        </div>

        <div className="grid grid-cols-1 xl:grid-cols-12 gap-6 items-start">
          {/* Left: Live PDF / Image Preview */}
          <div className="xl:col-span-6 bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden flex flex-col h-[78vh]">
            <div className="px-4 py-3 border-b border-zinc-800 flex items-center justify-between">
              <div className="min-w-0">
                <div className="text-sm font-semibold text-white truncate">
                  {selectedDoc.title}
                </div>
                {selectedDoc.correspondentName && (
                  <div className="text-xs text-zinc-400">{selectedDoc.correspondentName}</div>
                )}
              </div>
              {selectedDoc.bookedVerifier && (
                <span className="text-xs px-2.5 py-1 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/20">
                  Redan bokförd ({selectedDoc.bookedVerifier.series}
                  {selectedDoc.bookedVerifier.number})
                </span>
              )}
            </div>
            <iframe
              src={paperlessPreviewUrl(selectedDoc.id)}
              title={selectedDoc.title}
              className="w-full flex-1 bg-zinc-950"
            />
          </div>

          {/* Right: Booking Form */}
          <div className="xl:col-span-6 bg-zinc-900 border border-zinc-800 rounded-2xl p-6">
            <div className="mb-4 pb-3 border-b border-zinc-800">
              <h2 className="text-lg font-bold text-white">Bokför kvitto</h2>
              <p className="text-xs text-zinc-400 mt-0.5">
                Kvitto #{selectedDoc.id} kopplas automatiskt till verifikatet
                {status.bookedTag ? ` och taggas "${status.bookedTag}" i Paperless-ngx` : ''}.
              </p>
            </div>
            <VerifierBookingForm
              embedded
              initialPaperlessDoc={selectedDoc}
              onSuccess={() => {
                setSelectedDoc(null);
                refetch();
              }}
            />
          </div>
        </div>
      </div>
    );
  }

  // Receipt Inbox Grid
  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-white">Kvittoinkorg (Paperless-ngx)</h1>
          <p className="text-sm text-zinc-400 mt-1">
            Ansluten till <span className="font-mono text-zinc-300">{status.url}</span> ·{' '}
            {docs?.results.length ?? 0} dokument visas
          </p>
        </div>

        <button
          onClick={() => refetch()}
          className="flex items-center gap-2 px-3.5 py-2 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-xl text-xs font-medium text-zinc-200 self-start"
        >
          <RefreshCw size={14} className={isFetching ? 'animate-spin' : ''} />
          Uppdatera
        </button>
      </div>

      {/* Filters */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-4 flex flex-col md:flex-row gap-3 items-stretch md:items-center justify-between">
        <div className="flex flex-wrap items-center gap-3">
          <div className="inline-flex rounded-xl bg-zinc-800 p-1 border border-zinc-700">
            <button
              onClick={() => setUnbookedOnly(true)}
              className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                unbookedOnly ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Endast obokförda
            </button>
            <button
              onClick={() => setUnbookedOnly(false)}
              className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                !unbookedOnly ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Alla dokument
            </button>
          </div>

          <div className="flex items-center gap-2 bg-zinc-800 border border-zinc-700 rounded-xl px-3 py-1.5">
            <Tag size={14} className="text-zinc-400" />
            <select
              value={selectedTag}
              onChange={(e) => setSelectedTag(e.target.value)}
              className="bg-transparent text-xs text-zinc-200 focus:outline-none"
            >
              <option value="" className="bg-zinc-900">
                {status.inboxTag ? `Standard (${status.inboxTag})` : 'Alla taggar'}
              </option>
              {status.tags.map((t) => (
                <option key={t.id} value={t.name} className="bg-zinc-900">
                  {t.name}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="relative md:w-80">
          <Search
            size={15}
            className="absolute left-3 top-1/2 -translate-y-1/2 text-zinc-500"
          />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Sök kvitton (leverantör, OCR-text)..."
            className="w-full pl-9 pr-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500"
          />
        </div>
      </div>

      {/* Document Cards */}
      {docsLoading ? (
        <div className="py-16 text-center text-zinc-500 text-sm">Hämtar kvitton...</div>
      ) : !docs || docs.results.length === 0 ? (
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-12 text-center text-zinc-400">
          <CheckCircle2 size={36} className="mx-auto text-emerald-500/60 mb-3" />
          <p className="font-medium text-white">
            {unbookedOnly ? 'Alla kvitton är bokförda!' : 'Inga dokument hittades'}
          </p>
          <p className="text-xs text-zinc-500 mt-1">
            Skanna nya kvitton i Paperless-ngx eller ändra dina filter ovan.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
          {docs.results.map((doc) => (
            <div
              key={doc.id}
              className="bg-zinc-900 border border-zinc-800 hover:border-zinc-700 rounded-2xl overflow-hidden flex flex-col transition-all group"
            >
              <div className="h-44 bg-zinc-950 relative overflow-hidden border-b border-zinc-800">
                <img
                  src={paperlessThumbUrl(doc.id)}
                  alt={doc.title}
                  loading="lazy"
                  className="w-full h-full object-cover object-top opacity-90 group-hover:opacity-100 transition-opacity"
                />
                <div className="absolute top-3 right-3">
                  {doc.bookedVerifier ? (
                    <span className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-semibold bg-emerald-950/90 text-emerald-300 border border-emerald-500/40">
                      <CheckCircle2 size={12} />
                      {doc.bookedVerifier.series}
                      {doc.bookedVerifier.number}
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-semibold bg-amber-950/90 text-amber-300 border border-amber-500/40">
                      <Clock size={12} />
                      Obokförd
                    </span>
                  )}
                </div>
              </div>

              <div className="p-4 flex-1 flex flex-col justify-between gap-4">
                <div>
                  <h3 className="font-semibold text-zinc-100 text-sm line-clamp-2">{doc.title}</h3>
                  <div className="text-xs text-zinc-500 mt-1">
                    {doc.createdDate}
                    {doc.correspondentName ? ` · ${doc.correspondentName}` : ''}
                  </div>
                  {doc.tagNames.length > 0 && (
                    <div className="flex flex-wrap gap-1 mt-2.5">
                      {doc.tagNames.map((t) => (
                        <span
                          key={t}
                          className="text-[10px] px-2 py-0.5 rounded bg-zinc-800 text-zinc-400 border border-zinc-700/80"
                        >
                          {t}
                        </span>
                      ))}
                    </div>
                  )}
                </div>

                <div className="flex items-center gap-2">
                  <button
                    onClick={() => setSelectedDoc(doc)}
                    className="flex-1 py-2 px-3 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-xs font-semibold transition-colors"
                  >
                    {doc.bookedVerifier ? 'Visa / Bokför igen' : 'Bokför kvitto →'}
                  </button>
                  <a
                    href={doc.externalUrl}
                    target="_blank"
                    rel="noreferrer"
                    title="Öppna i Paperless-ngx"
                    className="p-2 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-xl text-zinc-400 hover:text-white"
                  >
                    <ExternalLink size={14} />
                  </a>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
