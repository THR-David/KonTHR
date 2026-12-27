import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import Layout, { type NavSection } from './components/Layout';
import Dashboard from './components/Dashboard';
import PaperlessInbox from './components/PaperlessInbox';
import BankReconciliation from './components/BankReconciliation';
import Invoices from './components/Invoices';
import VerifierList from './components/VerifierList';
import MileageLog from './components/MileageLog';
import AccountList from './components/AccountList';
import FiscalYearManager from './components/FiscalYearManager';
import SieImport from './components/SieImport';
import Reports, { type ReportTab } from './components/Reports';
import Settings from './components/Settings';
import CreateVerifierModal from './components/CreateVerifierModal';
import LoginGate from './components/LoginGate';
import { getAuthStatus } from './api/client';

function App() {
  const queryClient = useQueryClient();
  const [activeSection, setActiveSection] = useState<NavSection>('dashboard');
  const [quickCreateOpen, setQuickCreateOpen] = useState(false);
  const [reportInitialTab, setReportInitialTab] = useState<ReportTab | undefined>(undefined);
  const [ledgerAccountId, setLedgerAccountId] = useState<number | null>(null);

  const {
    data: authStatus,
    isLoading: authLoading,
    isError: authError,
    error,
    refetch: refetchAuth,
  } = useQuery({
    queryKey: ['authStatus'],
    queryFn: getAuthStatus,
    retry: 1,
  });

  if (authLoading) {
    return (
      <div className="flex flex-col items-center justify-center min-h-screen bg-zinc-950 gap-3">
        <div className="w-8 h-8 border-2 border-blue-500 border-t-transparent rounded-full animate-spin" />
        <div className="text-sm text-zinc-400">Ansluter till KonTHR-servern...</div>
      </div>
    );
  }

  if (authError) {
    return (
      <div className="flex items-center justify-center min-h-screen bg-zinc-950 p-4">
        <div className="bg-zinc-900 border border-red-500/20 p-8 rounded-2xl max-w-md w-full text-center space-y-4">
          <h1 className="text-xl font-bold text-white">Kunde inte nå servern</h1>
          <p className="text-sm text-zinc-400">{String(error)}</p>
          <button
            onClick={() => refetchAuth()}
            className="px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-medium"
          >
            Försök igen
          </button>
        </div>
      </div>
    );
  }

  if (authStatus?.authRequired && !authStatus.authenticated) {
    return (
      <LoginGate
        onSuccess={() => {
          queryClient.invalidateQueries();
          refetchAuth();
        }}
      />
    );
  }

  const handleOpenLedger = (accountId: number) => {
    setLedgerAccountId(accountId);
    setReportInitialTab('general-ledger');
    setActiveSection('rapporter');
  };

  return (
    <>
      <Layout
        activeSection={activeSection}
        onSectionChange={(sec) => {
          setActiveSection(sec);
          if (sec !== 'rapporter') {
            setReportInitialTab(undefined);
            setLedgerAccountId(null);
          }
        }}
        authEnabled={!!authStatus?.authRequired}
        onLogout={() => {
          queryClient.clear();
          refetchAuth();
        }}
      >
        {activeSection === 'dashboard' && (
          <Dashboard
            onNavigate={setActiveSection}
            onQuickCreateVerifier={() => setQuickCreateOpen(true)}
          />
        )}
        {activeSection === 'kvitton' && <PaperlessInbox onNavigate={setActiveSection} />}
        {activeSection === 'bank' && <BankReconciliation />}
        {activeSection === 'fakturor' && <Invoices />}
        {activeSection === 'verifikat' && <VerifierList />}
        {activeSection === 'korjournal' && <MileageLog />}
        {activeSection === 'konton' && <AccountList onOpenLedger={handleOpenLedger} />}
        {activeSection === 'rapporter' && (
          <Reports initialTab={reportInitialTab} initialAccountId={ledgerAccountId} />
        )}
        {activeSection === 'sie' && <SieImport />}
        {activeSection === 'räkenskapsår' && <FiscalYearManager />}
        {activeSection === 'inställningar' && <Settings />}
      </Layout>

      <CreateVerifierModal
        isOpen={quickCreateOpen}
        onClose={() => setQuickCreateOpen(false)}
      />
    </>
  );
}

export default App;
