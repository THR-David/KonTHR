import { type ReactNode, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  LayoutDashboard,
  FileText,
  BookOpen,
  Calendar,
  BarChart3,
  ArrowLeftRight,
  Receipt,
  FileSpreadsheet,
  Landmark,
  Car,
  Settings,
  Menu,
  X,
  Wallet,
  LogOut,
  Lock,
} from 'lucide-react';
import clsx from 'clsx';
import { getFiscalYears, getSettings, logout, setActiveFiscalYear } from '../api/client';

export type NavSection =
  | 'dashboard'
  | 'kvitton'
  | 'bank'
  | 'fakturor'
  | 'verifikat'
  | 'korjournal'
  | 'konton'
  | 'rapporter'
  | 'sie'
  | 'räkenskapsår'
  | 'inställningar';

interface LayoutProps {
  children: ReactNode;
  activeSection: NavSection;
  onSectionChange: (section: NavSection) => void;
  authEnabled: boolean;
  onLogout: () => void;
}

interface NavItem {
  id: NavSection;
  label: string;
  icon: React.ElementType;
}

const navItems: NavItem[] = [
  { id: 'dashboard', label: 'Översikt', icon: LayoutDashboard },
  { id: 'kvitton', label: 'Kvitton (Paperless)', icon: Receipt },
  { id: 'bank', label: 'Bankavstämning', icon: Landmark },
  { id: 'fakturor', label: 'Fakturor & Kunder', icon: FileSpreadsheet },
  { id: 'verifikat', label: 'Verifikat & Mallar', icon: FileText },
  { id: 'korjournal', label: 'Körjournal', icon: Car },
  { id: 'konton', label: 'Kontoplan & IB', icon: BookOpen },
  { id: 'rapporter', label: 'Rapporter', icon: BarChart3 },
  { id: 'sie', label: 'SIE4 & Backup', icon: ArrowLeftRight },
  { id: 'räkenskapsår', label: 'Räkenskapsår', icon: Calendar },
  { id: 'inställningar', label: 'Inställningar', icon: Settings },
];

const sectionTitles: Record<NavSection, string> = {
  dashboard: 'Översikt',
  kvitton: 'Kvitton — Paperless-ngx',
  bank: 'Bankavstämning (CSV)',
  fakturor: 'Fakturor & Kundregister',
  verifikat: 'Verifikat & Bokföringsmallar',
  korjournal: 'Körjournal (Milersättning)',
  konton: 'Kontoplan & Ingående balanser',
  rapporter: 'Rapporter',
  sie: 'SIE4 Import / Export & Säkerhetskopia',
  räkenskapsår: 'Räkenskapsår',
  inställningar: 'Inställningar',
};

export default function Layout({
  children,
  activeSection,
  onSectionChange,
  authEnabled,
  onLogout,
}: LayoutProps) {
  const [isSidebarOpen, setIsSidebarOpen] = useState(false);
  const queryClient = useQueryClient();

  const { data: fiscalYears = [] } = useQuery({
    queryKey: ['fiscalYears'],
    queryFn: getFiscalYears,
  });

  const { data: settings } = useQuery({
    queryKey: ['settings'],
    queryFn: getSettings,
  });

  const activeFy = fiscalYears.find((f) => f.isActive);

  const switchFyMutation = useMutation({
    mutationFn: setActiveFiscalYear,
    onSuccess: () => {
      queryClient.invalidateQueries();
    },
  });

  const handleLogout = async () => {
    await logout();
    onLogout();
  };

  return (
    <div className="min-h-screen bg-zinc-950 flex font-sans text-zinc-100 selection:bg-blue-500/30">
      {isSidebarOpen && (
        <div
          className="fixed inset-0 bg-black/60 z-20 lg:hidden backdrop-blur-sm no-print"
          onClick={() => setIsSidebarOpen(false)}
        />
      )}

      {/* Sidebar */}
      <aside
        className={clsx(
          'fixed inset-y-0 left-0 z-30 w-68 bg-zinc-900 border-r border-zinc-800 flex flex-col transition-transform duration-200 lg:relative lg:translate-x-0 transform no-print',
          isSidebarOpen ? 'translate-x-0' : '-translate-x-full',
        )}
      >
        <div className="h-16 px-6 flex items-center border-b border-zinc-800/80">
          <div className="flex items-center gap-3 text-blue-500">
            <div className="flex items-center justify-center p-2 rounded-xl bg-blue-500/10 border border-blue-500/20">
              <Wallet className="w-5 h-5" />
            </div>
            <div>
              <h1 className="text-base font-bold tracking-tight text-zinc-100 leading-none">
                KonTHR
              </h1>
              <span className="text-[11px] text-zinc-500 font-medium">Enskild Firma</span>
            </div>
          </div>
          <button
            onClick={() => setIsSidebarOpen(false)}
            className="ml-auto lg:hidden text-zinc-400 hover:text-white"
          >
            <X size={20} />
          </button>
        </div>

        <nav className="flex-1 px-3 py-5 space-y-1 overflow-y-auto">
          {navItems.map((item) => {
            const Icon = item.icon;
            const isActive = activeSection === item.id;
            return (
              <button
                key={item.id}
                onClick={() => {
                  onSectionChange(item.id);
                  setIsSidebarOpen(false);
                }}
                className={clsx(
                  'w-full flex items-center gap-3 px-3.5 py-2.5 rounded-xl text-sm font-medium transition-all duration-150',
                  isActive
                    ? 'bg-blue-600 text-white shadow-lg shadow-blue-600/20'
                    : 'text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800/60',
                )}
              >
                <Icon
                  size={18}
                  className={clsx(isActive ? 'text-blue-100' : 'text-zinc-500')}
                />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="p-4 border-t border-zinc-800/80 bg-zinc-900/60">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-xs font-bold text-white shrink-0">
              {(settings?.companyName || 'EF').slice(0, 2).toUpperCase()}
            </div>
            <div className="text-xs min-w-0 flex-1">
              <div className="font-semibold text-zinc-200 truncate">
                {settings?.companyName || 'Min Enskilda Firma'}
              </div>
              <div className="text-zinc-500 truncate">
                {settings?.orgNumber || 'Ange org.nr i Inställningar'}
              </div>
            </div>
            {authEnabled && (
              <button
                onClick={handleLogout}
                title="Logga ut"
                className="p-2 text-zinc-400 hover:text-white hover:bg-zinc-800 rounded-lg transition-colors"
              >
                <LogOut size={16} />
              </button>
            )}
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 flex flex-col h-screen overflow-hidden bg-zinc-950 relative">
        {/* Top Header */}
        <header className="h-16 flex items-center justify-between px-4 md:px-8 border-b border-zinc-800 bg-zinc-900/60 backdrop-blur-sm shrink-0 z-20 no-print">
          <div className="flex items-center gap-3">
            <button
              onClick={() => setIsSidebarOpen(true)}
              className="lg:hidden p-2 -ml-2 text-zinc-400 hover:text-white"
            >
              <Menu size={22} />
            </button>
            <h2 className="text-sm font-semibold text-zinc-200">
              {sectionTitles[activeSection]}
            </h2>
          </div>

          <div className="flex items-center gap-3">
            {fiscalYears.length > 0 && (
              <div className="flex items-center gap-2 bg-zinc-800/80 border border-zinc-700/80 rounded-xl px-3 py-1.5">
                <Calendar size={14} className="text-blue-400 shrink-0" />
                <select
                  aria-label="Aktivt räkenskapsår"
                  value={activeFy?.id ?? ''}
                  onChange={(e) => {
                    const id = Number(e.target.value);
                    if (id) switchFyMutation.mutate(id);
                  }}
                  className="bg-transparent text-xs font-medium text-zinc-100 focus:outline-none cursor-pointer"
                >
                  {fiscalYears.map((fy) => (
                    <option key={fy.id} value={fy.id} className="bg-zinc-900 text-zinc-100">
                      {fy.description} ({fy.startDate} – {fy.endDate})
                      {fy.isClosed ? ' [Stängt]' : ''}
                    </option>
                  ))}
                </select>
                {activeFy?.isClosed && (
                  <span title="Stängt räkenskapsår" className="text-amber-400">
                    <Lock size={13} />
                  </span>
                )}
              </div>
            )}
          </div>
        </header>

        <div className="flex-1 overflow-auto">
          <div className="container mx-auto max-w-7xl w-full p-4 md:p-8">{children}</div>
        </div>
      </main>
    </div>
  );
}
