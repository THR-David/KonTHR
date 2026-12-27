import { useQuery } from '@tanstack/react-query';
import {
  getVerifiers,
  getActiveFiscalYear,
  getIncomeStatement,
  getMonthlyOverview,
  getBalanceSheet,
  getPaperlessStatus,
  getPaperlessDocuments,
  backupDownloadUrl,
} from '../api/client';
import type { NavSection } from './Layout';
import { formatSEK } from '../utils/templates';
import {
  TrendingUp,
  TrendingDown,
  Files,
  ArrowRight,
  PlusCircle,
  Upload,
  PieChart,
  Receipt,
  Wallet,
  Landmark,
  Download,
  CheckCircle2,
  AlertCircle,
} from 'lucide-react';
import clsx from 'clsx';

interface DashboardProps {
  onNavigate: (section: NavSection) => void;
  onQuickCreateVerifier: () => void;
}

function StatCard({
  title,
  value,
  subtitle,
  icon: Icon,
  badge,
}: {
  title: string;
  value: string;
  subtitle?: string;
  icon: React.ElementType;
  badge?: { label: string; positive: boolean };
}) {
  return (
    <div className="bg-zinc-900 border border-zinc-800 p-6 rounded-2xl hover:border-zinc-700 transition-all">
      <div className="flex items-start justify-between mb-4">
        <div className="p-2.5 bg-zinc-800 rounded-xl text-blue-400">
          <Icon size={20} />
        </div>
        {badge && (
          <div
            className={clsx(
              'flex items-center gap-1 text-xs font-semibold px-2.5 py-1 rounded-full border',
              badge.positive
                ? 'bg-emerald-500/10 border-emerald-500/20 text-emerald-400'
                : 'bg-rose-500/10 border-rose-500/20 text-rose-400',
            )}
          >
            {badge.positive ? <TrendingUp size={13} /> : <TrendingDown size={13} />}
            <span>{badge.label}</span>
          </div>
        )}
      </div>
      <div className="text-2xl md:text-3xl font-bold text-white tracking-tight font-mono">
        {value}
      </div>
      <div className="text-xs font-semibold text-zinc-400 uppercase tracking-wider mt-1">
        {title}
      </div>
      {subtitle && <div className="text-xs text-zinc-500 mt-3 pt-3 border-t border-zinc-800/80">{subtitle}</div>}
    </div>
  );
}

function ActionCard({
  title,
  description,
  icon: Icon,
  onClick,
}: {
  title: string;
  description: string;
  icon: React.ElementType;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className="w-full text-left p-5 rounded-2xl border border-zinc-800 bg-zinc-900 hover:bg-zinc-800/70 hover:border-zinc-700 transition-all group flex items-center gap-4"
    >
      <div className="p-3 rounded-xl bg-zinc-800 text-zinc-300 group-hover:bg-blue-600 group-hover:text-white transition-colors shrink-0">
        <Icon size={20} />
      </div>
      <div className="flex-1 min-w-0">
        <h3 className="font-semibold text-zinc-100 group-hover:text-white truncate">{title}</h3>
        <p className="text-xs text-zinc-500 mt-0.5 truncate">{description}</p>
      </div>
      <ArrowRight
        size={18}
        className="text-zinc-600 group-hover:text-white group-hover:translate-x-0.5 transition-all shrink-0"
      />
    </button>
  );
}

export default function Dashboard({ onNavigate, onQuickCreateVerifier }: DashboardProps) {
  const { data: activeFiscalYear } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const fyId = activeFiscalYear?.id;

  const { data: verifiers = [] } = useQuery({
    queryKey: ['verifiers', fyId],
    queryFn: () => getVerifiers({ fiscalYearId: fyId }),
    enabled: fyId !== undefined,
  });

  const { data: incomeStatement } = useQuery({
    queryKey: ['incomeStatement', fyId],
    queryFn: () => getIncomeStatement(fyId),
    enabled: fyId !== undefined,
  });

  const { data: balanceSheet } = useQuery({
    queryKey: ['balanceSheet', fyId],
    queryFn: () => getBalanceSheet(fyId),
    enabled: fyId !== undefined,
  });

  const { data: monthly = [] } = useQuery({
    queryKey: ['monthlyOverview', fyId],
    queryFn: () => getMonthlyOverview(fyId),
    enabled: fyId !== undefined,
  });

  const { data: paperlessStatus } = useQuery({
    queryKey: ['paperlessStatus'],
    queryFn: getPaperlessStatus,
    retry: false,
  });

  const { data: unbookedDocs } = useQuery({
    queryKey: ['paperlessUnbookedPreview', paperlessStatus?.inboxTag],
    queryFn: () =>
      getPaperlessDocuments({
        tag: paperlessStatus?.inboxTag || undefined,
        unbookedOnly: true,
        page: 1,
      }),
    enabled: !!paperlessStatus?.connected,
    retry: false,
  });

  // Cash & Bank balance (19xx accounts)
  const cashBankBalance =
    balanceSheet?.assets
      .filter((a) => a.accountNumber >= 1900 && a.accountNumber <= 1999)
      .reduce((sum, a) => sum + a.balance, 0) ?? 0;

  const totalRev = incomeStatement?.totalRevenue ?? 0;
  const totalExp = incomeStatement?.totalExpenses ?? 0;
  const netIncome = incomeStatement?.netIncome ?? 0;
  const profitMargin = totalRev > 0 ? ((netIncome / totalRev) * 100).toFixed(1) : '0.0';

  const maxMonthlyVal = Math.max(
    1,
    ...monthly.map((m) => Math.max(m.revenue, m.expenses)),
  );

  return (
    <div className="space-y-8">
      {/* Header */}
      <div className="flex flex-col md:flex-row md:items-end justify-between gap-4">
        <div>
          <h1 className="text-3xl font-bold text-white tracking-tight">Översikt</h1>
          <p className="text-zinc-400 text-sm mt-1">
            {activeFiscalYear
              ? `Visar nyckeltal för ${activeFiscalYear.description} (${activeFiscalYear.startDate} – ${activeFiscalYear.endDate})`
              : 'Skapa eller välj ett räkenskapsår för att komma igång.'}
          </p>
        </div>

        <div className="flex items-center gap-3">
          <button
            onClick={onQuickCreateVerifier}
            className="flex items-center gap-2 px-4 py-2.5 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-medium shadow-lg shadow-blue-600/20 transition-all"
          >
            <PlusCircle size={17} />
            <span>Nytt verifikat</span>
          </button>
        </div>
      </div>

      {/* KPI Grid */}
      <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-5">
        <StatCard
          title="Omsättning"
          value={formatSEK(totalRev, 0)}
          subtitle={`Kostnader: ${formatSEK(totalExp, 0)}`}
          icon={TrendingUp}
        />
        <StatCard
          title="Resultat"
          value={formatSEK(netIncome, 0)}
          subtitle="Intäkter minus kostnader"
          icon={Wallet}
          badge={{ label: `${profitMargin}% marginal`, positive: netIncome >= 0 }}
        />
        <StatCard
          title="Kassa & Bank (19xx)"
          value={formatSEK(cashBankBalance, 0)}
          subtitle={
            balanceSheet
              ? balanceSheet.isBalanced
                ? 'Balansräkning i balans'
                : 'Obs: Balansräkning obalanserad'
              : 'Laddar...'
          }
          icon={Landmark}
        />
        <StatCard
          title="Verifikat"
          value={String(verifiers.length)}
          subtitle="Bokförda under räkenskapsåret"
          icon={Files}
        />
      </div>

      {/* Main Grid: Chart + Paperless Status */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Monthly Bar Chart */}
        <div className="lg:col-span-2 bg-zinc-900 border border-zinc-800 rounded-2xl p-6">
          <div className="flex items-center justify-between mb-6">
            <div>
              <h2 className="text-lg font-bold text-white">Månadsöversikt</h2>
              <p className="text-xs text-zinc-500">Intäkter och kostnader per månad</p>
            </div>
            <div className="flex items-center gap-4 text-xs text-zinc-400">
              <span className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded-sm bg-emerald-500" />
                Intäkter
              </span>
              <span className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded-sm bg-rose-500/80" />
                Kostnader
              </span>
            </div>
          </div>

          {monthly.length === 0 ? (
            <div className="h-52 flex flex-col items-center justify-center text-zinc-500 text-sm border border-dashed border-zinc-800 rounded-xl">
              <p>Ingen transaktionshistorik för valt räkenskapsår ännu.</p>
              <button
                onClick={() => onNavigate('sie')}
                className="mt-3 text-blue-400 hover:text-blue-300 text-xs font-medium"
              >
                Importera en SIE4-fil eller skapa ditt första verifikat →
              </button>
            </div>
          ) : (
            <div className="h-56 flex items-end gap-2 sm:gap-3 pt-4 overflow-x-auto">
              {monthly.map((m) => {
                const revH = Math.max(2, Math.round((m.revenue / maxMonthlyVal) * 160));
                const expH = Math.max(2, Math.round((m.expenses / maxMonthlyVal) * 160));
                return (
                  <div
                    key={m.month}
                    className="flex-1 min-w-[44px] flex flex-col items-center gap-2 group"
                  >
                    <div className="w-full flex items-end justify-center gap-1 h-44">
                      <div
                        style={{ height: `${revH}px` }}
                        title={`Intäkter ${m.month}: ${formatSEK(m.revenue, 0)}`}
                        className="w-3.5 sm:w-4 bg-emerald-500/85 hover:bg-emerald-400 rounded-t transition-all"
                      />
                      <div
                        style={{ height: `${expH}px` }}
                        title={`Kostnader ${m.month}: ${formatSEK(m.expenses, 0)}`}
                        className="w-3.5 sm:w-4 bg-rose-500/75 hover:bg-rose-400 rounded-t transition-all"
                      />
                    </div>
                    <span className="text-[11px] font-mono text-zinc-500 group-hover:text-zinc-300">
                      {m.month.slice(5)}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Paperless-ngx Status Panel */}
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 flex flex-col justify-between">
          <div>
            <div className="flex flex-wrap items-center justify-between gap-2 mb-4">
              <h2 className="text-lg font-bold text-white flex items-center gap-2 whitespace-nowrap">
                <Receipt size={19} className="text-emerald-400 shrink-0" />
                Paperless-ngx
              </h2>
              {paperlessStatus?.connected ? (
                <span className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1 rounded-full bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 whitespace-nowrap">
                  <CheckCircle2 size={12} /> Ansluten
                </span>
              ) : (
                <span className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1 rounded-full bg-zinc-800 text-zinc-400 border border-zinc-700 whitespace-nowrap">
                  <AlertCircle size={12} /> Ej konfigurerad
                </span>
              )}
            </div>

            {paperlessStatus?.connected ? (
              <div className="space-y-4">
                <div className="p-4 rounded-xl bg-zinc-800/60 border border-zinc-700/60">
                  <div className="text-3xl font-bold text-white font-mono">
                    {unbookedDocs?.results.length ?? 0}
                  </div>
                  <div className="text-xs text-zinc-400 mt-1">
                    Obokförda kvitton i Paperless-ngx
                    {paperlessStatus.inboxTag ? ` (tagg: ${paperlessStatus.inboxTag})` : ''}
                  </div>
                </div>
                <p className="text-xs text-zinc-500">
                  Totalt {paperlessStatus.documentCount} dokument indexerade på{' '}
                  <span className="text-zinc-300 font-mono">{paperlessStatus.url}</span>.
                </p>
              </div>
            ) : (
              <p className="text-sm text-zinc-400 leading-relaxed">
                Koppla din lokala Paperless-ngx-instans på Proxmox för att visa inskannade kvitton
                sida vid sida medan du bokför och automatiskt tagga dem som bokförda.
              </p>
            )}
          </div>

          <div className="mt-6 pt-4 border-t border-zinc-800 flex gap-2">
            {paperlessStatus?.connected ? (
              <button
                onClick={() => onNavigate('kvitton')}
                className="w-full py-2.5 px-4 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl text-sm font-medium transition-colors"
              >
                Öppna kvittoinkorgen →
              </button>
            ) : (
              <button
                onClick={() => onNavigate('inställningar')}
                className="w-full py-2.5 px-4 bg-zinc-800 hover:bg-zinc-700 text-white rounded-xl text-sm font-medium transition-colors border border-zinc-700"
              >
                Konfigurera Paperless-ngx →
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Quick Actions */}
      <div>
        <h2 className="text-lg font-bold text-white mb-4">Snabba åtgärder</h2>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <ActionCard
            title="Bokför kvitton"
            description="Split-screen från Paperless-ngx"
            icon={Receipt}
            onClick={() => onNavigate('kvitton')}
          />
          <ActionCard
            title="Rapporter & Moms"
            description="Resultat, Balans, Huvudbok, Moms, NE"
            icon={PieChart}
            onClick={() => onNavigate('rapporter')}
          />
          <ActionCard
            title="SIE4 Import / Export"
            description="Läs in eller exportera .se-filer"
            icon={Upload}
            onClick={() => onNavigate('sie')}
          />
          <ActionCard
            title="Ladda ner backup"
            description="Komplett SQLite-säkerhetskopia"
            icon={Download}
            onClick={() => {
              window.location.href = backupDownloadUrl();
            }}
          />
        </div>
      </div>
    </div>
  );
}
