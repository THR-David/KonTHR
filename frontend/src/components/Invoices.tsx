import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  cancelInvoice,
  createCustomer,
  createInvoice,
  deleteCustomer,
  deleteInvoice,
  getActiveFiscalYear,
  getCustomers,
  getInvoices,
  getNextInvoiceNumber,
  getSettings,
  markInvoicePaid,
  markInvoiceSent,
} from '../api/client';
import type { Invoice, InvoiceLineInput, NewCustomer } from '../types/models';
import InvoicePrintModal from './InvoicePrintModal';
import { formatSEK } from '../utils/templates';
import {
  FileSpreadsheet,
  Plus,
  Users,
  Printer,
  Send,
  CheckCircle2,
  XCircle,
  Trash2,
  X,
  AlertCircle,
} from 'lucide-react';

function addDays(isoDate: string, days: number): string {
  const d = new Date(isoDate + 'T00:00:00');
  if (isNaN(d.getTime())) return isoDate;
  d.setDate(d.getDate() + days);
  return d.toISOString().split('T')[0];
}

export default function Invoices() {
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<'invoices' | 'customers'>('invoices');
  const [printInvoice, setPrintInvoice] = useState<Invoice | null>(null);
  const [showCreateInvoice, setShowCreateInvoice] = useState(false);
  const [showCreateCustomer, setShowCreateCustomer] = useState(false);
  const [payingInvoice, setPayingInvoice] = useState<Invoice | null>(null);
  const [paidDate, setPaidDate] = useState(new Date().toISOString().split('T')[0]);
  const [autoBookPayment, setAutoBookPayment] = useState(true);

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const { data: settings } = useQuery({
    queryKey: ['settings'],
    queryFn: getSettings,
  });

  const { data: customers = [] } = useQuery({
    queryKey: ['customers'],
    queryFn: getCustomers,
  });

  const { data: invoices = [], isLoading } = useQuery({
    queryKey: ['invoices', activeFy?.id],
    queryFn: () => getInvoices(activeFy?.id),
  });

  const { data: nextInvNum } = useQuery({
    queryKey: ['nextInvoiceNumber'],
    queryFn: getNextInvoiceNumber,
    enabled: showCreateInvoice,
  });

  // Create Invoice Form State
  const today = new Date().toISOString().split('T')[0];
  const [customerId, setCustomerId] = useState<number>(0);
  const [issueDate, setIssueDate] = useState(today);
  const [dueDate, setDueDate] = useState(addDays(today, 30));
  const [ourRef, setOurRef] = useState('');
  const [yourRef, setYourRef] = useState('');
  const [notes, setNotes] = useState('');
  const [lines, setLines] = useState<InvoiceLineInput[]>([
    { description: '', quantity: '1', unit: 'tim', unitPrice: '', vatRate: 25 },
  ]);

  // Create Customer Form State
  const [custForm, setCustForm] = useState<NewCustomer>({
    name: '',
    orgNumber: '',
    email: '',
    phone: '',
    address: '',
    postalCode: '',
    city: '',
    country: 'Sverige',
    reference: '',
    paymentTermsDays: 30,
  });

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ['invoices'] });
    queryClient.invalidateQueries({ queryKey: ['nextInvoiceNumber'] });
    queryClient.invalidateQueries({ queryKey: ['verifiers'] });
    queryClient.invalidateQueries({ queryKey: ['incomeStatement'] });
    queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
    queryClient.invalidateQueries({ queryKey: ['monthlyOverview'] });
    queryClient.invalidateQueries({ queryKey: ['accountBalances'] });
  };

  const createCustMutation = useMutation({
    mutationFn: createCustomer,
    onSuccess: (created) => {
      queryClient.invalidateQueries({ queryKey: ['customers'] });
      setShowCreateCustomer(false);
      setCustomerId(created.id);
      if (created.reference) setYourRef(created.reference);
      setDueDate(addDays(issueDate, created.paymentTermsDays || 30));
      setCustForm({
        name: '',
        orgNumber: '',
        email: '',
        phone: '',
        address: '',
        postalCode: '',
        city: '',
        country: 'Sverige',
        reference: '',
        paymentTermsDays: 30,
      });
    },
  });

  const deleteCustMutation = useMutation({
    mutationFn: deleteCustomer,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['customers'] }),
  });

  const createInvMutation = useMutation({
    mutationFn: () =>
      createInvoice({
        customerId,
        fiscalYearId: activeFy?.id ?? null,
        issueDate,
        dueDate,
        ourReference: ourRef,
        yourReference: yourRef,
        notes,
        lines,
      }),
    onSuccess: (created) => {
      invalidateAll();
      setShowCreateInvoice(false);
      setLines([{ description: '', quantity: '1', unit: 'tim', unitPrice: '', vatRate: 25 }]);
      setNotes('');
      setPrintInvoice(created);
    },
  });

  const sendMutation = useMutation({
    mutationFn: markInvoiceSent,
    onSuccess: invalidateAll,
  });

  const payMutation = useMutation({
    mutationFn: () =>
      markInvoicePaid(payingInvoice!.id, {
        paidDate,
        createVerifier: autoBookPayment,
        bankAccountNumber: 1930,
      }),
    onSuccess: () => {
      invalidateAll();
      setPayingInvoice(null);
    },
  });

  const cancelMutation = useMutation({
    mutationFn: cancelInvoice,
    onSuccess: invalidateAll,
  });

  const deleteInvMutation = useMutation({
    mutationFn: deleteInvoice,
    onSuccess: invalidateAll,
  });

  // Live preview totals in Create Invoice modal
  const draftTotals = lines.reduce(
    (acc, l) => {
      const q = parseFloat(l.quantity.replace(',', '.')) || 0;
      const p = parseFloat(l.unitPrice.replace(',', '.')) || 0;
      const net = Math.round(q * p * 100);
      const vat = Math.round((net * l.vatRate) / 100);
      return { net: acc.net + net, vat: acc.vat + vat, total: acc.total + net + vat };
    },
    { net: 0, vat: 0, total: 0 },
  );

  // KPIs
  const unpaidTotal = invoices
    .filter((i) => i.status === 'sent' || i.status === 'draft')
    .reduce((s, i) => s + i.total, 0);
  const overdueCount = invoices.filter(
    (i) => i.status === 'sent' && i.dueDate < today,
  ).length;
  const paidTotal = invoices
    .filter((i) => i.status === 'paid')
    .reduce((s, i) => s + i.total, 0);

  const statusBadge = (inv: Invoice) => {
    if (inv.status === 'paid') {
      return (
        <span className="px-2.5 py-0.5 rounded-full text-xs font-semibold bg-emerald-500/15 text-emerald-400 border border-emerald-500/20">
          Betald
        </span>
      );
    }
    if (inv.status === 'cancelled') {
      return (
        <span className="px-2.5 py-0.5 rounded-full text-xs font-semibold bg-zinc-800 text-zinc-500 border border-zinc-700">
          Makulerad
        </span>
      );
    }
    if (inv.status === 'sent') {
      const isOverdue = inv.dueDate < today;
      return isOverdue ? (
        <span className="px-2.5 py-0.5 rounded-full text-xs font-semibold bg-rose-500/15 text-rose-400 border border-rose-500/20">
          Förfallen
        </span>
      ) : (
        <span className="px-2.5 py-0.5 rounded-full text-xs font-semibold bg-blue-500/15 text-blue-400 border border-blue-500/20">
          Skickad
        </span>
      );
    }
    return (
      <span className="px-2.5 py-0.5 rounded-full text-xs font-semibold bg-amber-500/15 text-amber-400 border border-amber-500/20">
        Utkast
      </span>
    );
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div className="flex items-center gap-3">
          <div className="p-2.5 bg-zinc-900 rounded-xl text-blue-400 border border-zinc-800">
            <FileSpreadsheet size={20} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-white">Fakturor & Kunder</h1>
            <p className="text-xs text-zinc-400">
              Skapa svenska kundfakturor (PDF) med automatisk bokföring vid betalning
            </p>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <div className="inline-flex bg-zinc-900 border border-zinc-800 rounded-xl p-1">
            <button
              onClick={() => setTab('invoices')}
              className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                tab === 'invoices' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Fakturor ({invoices.length})
            </button>
            <button
              onClick={() => setTab('customers')}
              className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                tab === 'customers' ? 'bg-blue-600 text-white' : 'text-zinc-400 hover:text-white'
              }`}
            >
              Kundregister ({customers.length})
            </button>
          </div>

          {tab === 'invoices' ? (
            <button
              onClick={() => {
                setShowCreateInvoice(true);
                setDueDate(addDays(issueDate, settings?.defaultPaymentDays ?? 30));
              }}
              className="flex items-center gap-2 px-4 py-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl font-semibold text-sm transition-colors"
            >
              <Plus size={16} /> Ny faktura
            </button>
          ) : (
            <button
              onClick={() => setShowCreateCustomer(true)}
              className="flex items-center gap-2 px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl font-semibold text-sm transition-colors"
            >
              <Plus size={16} /> Ny kund
            </button>
          )}
        </div>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">Obetalda fakturor</div>
          <div className="text-2xl font-bold font-mono text-white mt-1">
            {formatSEK(unpaidTotal)}
          </div>
        </div>
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">Förfallna</div>
          <div
            className={`text-2xl font-bold font-mono mt-1 ${
              overdueCount > 0 ? 'text-rose-400' : 'text-zinc-200'
            }`}
          >
            {overdueCount} st
          </div>
        </div>
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">Betalda (inkl. moms)</div>
          <div className="text-2xl font-bold font-mono text-emerald-400 mt-1">
            {formatSEK(paidTotal)}
          </div>
        </div>
      </div>

      {tab === 'invoices' ? (
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
          {isLoading ? (
            <div className="p-10 text-center text-zinc-500 text-sm">Laddar fakturor...</div>
          ) : invoices.length === 0 ? (
            <div className="p-12 text-center space-y-3">
              <FileSpreadsheet size={32} className="mx-auto text-zinc-600" />
              <div className="text-sm font-semibold text-white">Inga kundfakturor ännu</div>
              <p className="text-xs text-zinc-500">
                Fyll i Bankgiro/Swish och Momsreg.nr under Inställningar och skapa din första
                faktura här.
              </p>
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left">
                <thead className="bg-zinc-800/40 border-b border-zinc-800 text-[11px] uppercase text-zinc-400">
                  <tr>
                    <th className="px-5 py-3.5 w-24">Fakt.nr</th>
                    <th className="px-4 py-3.5">Kund</th>
                    <th className="px-4 py-3.5 w-28">Datum</th>
                    <th className="px-4 py-3.5 w-28">Förfaller</th>
                    <th className="px-4 py-3.5 w-28">Status</th>
                    <th className="px-4 py-3.5 text-right w-36">Belopp</th>
                    <th className="px-5 py-3.5 text-right">Åtgärder</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/60">
                  {invoices.map((inv) => (
                    <tr key={inv.id} className="hover:bg-zinc-800/30">
                      <td className="px-5 py-3.5 font-mono font-bold text-blue-400">
                        #{inv.invoiceNumber}
                      </td>
                      <td className="px-4 py-3.5 text-sm font-medium text-zinc-100">
                        {inv.customer.name}
                      </td>
                      <td className="px-4 py-3.5 font-mono text-xs text-zinc-400">
                        {inv.issueDate}
                      </td>
                      <td className="px-4 py-3.5 font-mono text-xs text-zinc-400">
                        {inv.dueDate}
                      </td>
                      <td className="px-4 py-3.5">{statusBadge(inv)}</td>
                      <td className="px-4 py-3.5 text-right font-mono text-sm text-zinc-100">
                        {formatSEK(inv.total)}
                      </td>
                      <td className="px-5 py-3.5 text-right whitespace-nowrap space-x-2">
                        <button
                          onClick={() => setPrintInvoice(inv)}
                          title="Visa / Skriv ut PDF"
                          className="inline-flex items-center gap-1 px-2.5 py-1.5 bg-zinc-800 hover:bg-zinc-700 text-zinc-200 rounded-lg text-xs"
                        >
                          <Printer size={13} /> PDF
                        </button>
                        {inv.status === 'draft' && (
                          <button
                            onClick={() => sendMutation.mutate(inv.id)}
                            title="Markera som skickad"
                            className="inline-flex items-center gap-1 px-2.5 py-1.5 bg-blue-600/20 hover:bg-blue-600/30 text-blue-400 border border-blue-500/20 rounded-lg text-xs"
                          >
                            <Send size={13} /> Skickad
                          </button>
                        )}
                        {(inv.status === 'draft' || inv.status === 'sent') && (
                          <button
                            onClick={() => {
                              setPayingInvoice(inv);
                              setPaidDate(today);
                            }}
                            title="Markera betald och bokför"
                            className="inline-flex items-center gap-1 px-2.5 py-1.5 bg-emerald-600/20 hover:bg-emerald-600/30 text-emerald-400 border border-emerald-500/20 rounded-lg text-xs font-semibold"
                          >
                            <CheckCircle2 size={13} /> Betald
                          </button>
                        )}
                        {inv.status === 'sent' && (
                          <button
                            onClick={() => {
                              if (confirm(`Makulera faktura #${inv.invoiceNumber}?`)) {
                                cancelMutation.mutate(inv.id);
                              }
                            }}
                            title="Makulera"
                            className="p-1.5 text-zinc-500 hover:text-amber-400"
                          >
                            <XCircle size={14} />
                          </button>
                        )}
                        {inv.status === 'draft' && (
                          <button
                            onClick={() => {
                              if (confirm(`Radera utkast #${inv.invoiceNumber}?`)) {
                                deleteInvMutation.mutate(inv.id);
                              }
                            }}
                            title="Radera utkast"
                            className="p-1.5 text-zinc-500 hover:text-red-400"
                          >
                            <Trash2 size={14} />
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
      ) : (
        /* Customers Tab */
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
          {customers.length === 0 ? (
            <div className="p-12 text-center space-y-3">
              <Users size={32} className="mx-auto text-zinc-600" />
              <div className="text-sm font-semibold text-white">Inga kunder sparade ännu</div>
              <button
                onClick={() => setShowCreateCustomer(true)}
                className="px-4 py-2 bg-blue-600 text-white rounded-xl text-xs font-semibold"
              >
                + Lägg till din första kund
              </button>
            </div>
          ) : (
            <table className="w-full text-left">
              <thead className="bg-zinc-800/40 border-b border-zinc-800 text-[11px] uppercase text-zinc-400">
                <tr>
                  <th className="px-5 py-3.5">Kund</th>
                  <th className="px-4 py-3.5">Org.nr</th>
                  <th className="px-4 py-3.5">E-post / Kontakt</th>
                  <th className="px-4 py-3.5">Ort</th>
                  <th className="px-4 py-3.5">Villkor</th>
                  <th className="px-5 py-3.5 w-16" />
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-800/60">
                {customers.map((c) => (
                  <tr key={c.id} className="hover:bg-zinc-800/30 text-sm">
                    <td className="px-5 py-3.5 font-semibold text-white">{c.name}</td>
                    <td className="px-4 py-3.5 font-mono text-xs text-zinc-400">
                      {c.orgNumber || '—'}
                    </td>
                    <td className="px-4 py-3.5 text-xs text-zinc-300">
                      {c.email || c.phone || '—'}
                    </td>
                    <td className="px-4 py-3.5 text-xs text-zinc-400">{c.city || '—'}</td>
                    <td className="px-4 py-3.5 text-xs text-zinc-400">
                      {c.paymentTermsDays} dagar
                    </td>
                    <td className="px-5 py-3.5 text-right">
                      <button
                        onClick={() => {
                          if (confirm(`Ta bort kund ${c.name}?`)) deleteCustMutation.mutate(c.id);
                        }}
                        className="text-zinc-500 hover:text-red-400 p-1"
                      >
                        <Trash2 size={14} />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}

      {/* CREATE INVOICE MODAL */}
      {showCreateInvoice && (
        <div className="fixed inset-0 bg-zinc-950/85 backdrop-blur-sm z-50 flex items-center justify-center p-4">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-4xl w-full max-h-[92vh] flex flex-col overflow-hidden shadow-2xl">
            <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
              <div>
                <h2 className="text-lg font-bold text-white">
                  Ny kundfaktura {nextInvNum ? `#${nextInvNum}` : ''}
                </h2>
                <p className="text-xs text-zinc-400">
                  Skapar ett fakturautkast som du kan granska, spara som PDF och bokföra vid
                  betalning
                </p>
              </div>
              <button
                onClick={() => setShowCreateInvoice(false)}
                className="text-zinc-400 hover:text-white p-1"
              >
                <X size={20} />
              </button>
            </div>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                createInvMutation.mutate();
              }}
              className="flex-1 overflow-y-auto p-6 space-y-5"
            >
              <div className="grid grid-cols-1 md:grid-cols-12 gap-4">
                <div className="md:col-span-6">
                  <div className="flex items-center justify-between mb-1.5">
                    <label className="text-xs font-semibold text-zinc-400 uppercase">Kund</label>
                    <button
                      type="button"
                      onClick={() => setShowCreateCustomer(true)}
                      className="text-xs text-blue-400 hover:text-blue-300 font-medium"
                    >
                      + Ny kund
                    </button>
                  </div>
                  <select
                    required
                    value={customerId}
                    onChange={(e) => {
                      const id = Number(e.target.value);
                      setCustomerId(id);
                      const c = customers.find((x) => x.id === id);
                      if (c) {
                        if (c.reference) setYourRef(c.reference);
                        setDueDate(addDays(issueDate, c.paymentTermsDays || 30));
                      }
                    }}
                    className="w-full px-3 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  >
                    <option value={0}>Välj kund...</option>
                    {customers.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name} {c.orgNumber ? `(${c.orgNumber})` : ''}
                      </option>
                    ))}
                  </select>
                </div>

                <div className="md:col-span-3">
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Fakturadatum
                  </label>
                  <input
                    type="date"
                    required
                    value={issueDate}
                    onChange={(e) => {
                      setIssueDate(e.target.value);
                      const c = customers.find((x) => x.id === customerId);
                      setDueDate(
                        addDays(e.target.value, c?.paymentTermsDays ?? settings?.defaultPaymentDays ?? 30),
                      );
                    }}
                    className="w-full px-3 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white [color-scheme:dark]"
                  />
                </div>

                <div className="md:col-span-3">
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Förfallodatum
                  </label>
                  <input
                    type="date"
                    required
                    value={dueDate}
                    onChange={(e) => setDueDate(e.target.value)}
                    className="w-full px-3 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white [color-scheme:dark]"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Vår referens
                  </label>
                  <input
                    type="text"
                    value={ourRef}
                    onChange={(e) => setOurRef(e.target.value)}
                    placeholder="Ditt namn"
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Er referens
                  </label>
                  <input
                    type="text"
                    value={yourRef}
                    onChange={(e) => setYourRef(e.target.value)}
                    placeholder="Kundens kontaktperson / beställningsnr"
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
              </div>

              {/* Line Items */}
              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-2">
                  Fakturarader (priser exkl. moms)
                </label>
                <div className="border border-zinc-800 rounded-xl overflow-hidden bg-zinc-950/50">
                  <table className="w-full">
                    <thead className="bg-zinc-800/50 text-[11px] uppercase text-zinc-400">
                      <tr>
                        <th className="px-3 py-2 text-left">Beskrivning</th>
                        <th className="px-2 py-2 text-right w-20">Antal</th>
                        <th className="px-2 py-2 text-left w-20">Enhet</th>
                        <th className="px-2 py-2 text-right w-28">Á-pris</th>
                        <th className="px-2 py-2 text-right w-20">Moms</th>
                        <th className="px-2 py-2 w-10" />
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-800/70">
                      {lines.map((line, idx) => (
                        <tr key={idx}>
                          <td className="px-2 py-2">
                            <input
                              type="text"
                              required
                              value={line.description}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], description: e.target.value };
                                setLines(next);
                              }}
                              placeholder="t.ex. Konsultarbete, Service..."
                              className="w-full px-2.5 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg text-xs text-white"
                            />
                          </td>
                          <td className="px-2 py-2">
                            <input
                              type="text"
                              required
                              value={line.quantity}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], quantity: e.target.value };
                                setLines(next);
                              }}
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg text-xs text-right font-mono text-white"
                            />
                          </td>
                          <td className="px-2 py-2">
                            <input
                              type="text"
                              value={line.unit}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], unit: e.target.value };
                                setLines(next);
                              }}
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg text-xs text-white"
                            />
                          </td>
                          <td className="px-2 py-2">
                            <input
                              type="number"
                              step="0.01"
                              required
                              value={line.unitPrice}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], unitPrice: e.target.value };
                                setLines(next);
                              }}
                              placeholder="0.00"
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg text-xs text-right font-mono text-white"
                            />
                          </td>
                          <td className="px-2 py-2">
                            <select
                              value={line.vatRate}
                              onChange={(e) => {
                                const next = [...lines];
                                next[idx] = { ...next[idx], vatRate: Number(e.target.value) };
                                setLines(next);
                              }}
                              className="w-full px-2 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg text-xs text-white"
                            >
                              <option value={25}>25%</option>
                              <option value={12}>12%</option>
                              <option value={6}>6%</option>
                              <option value={0}>0%</option>
                            </select>
                          </td>
                          <td className="px-2 py-2 text-center">
                            {lines.length > 1 && (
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
                        { description: '', quantity: '1', unit: 'st', unitPrice: '', vatRate: 25 },
                      ])
                    }
                    className="w-full py-2.5 px-4 bg-zinc-800/30 hover:bg-zinc-800/60 text-xs text-blue-400 font-medium text-left border-t border-zinc-800"
                  >
                    + Lägg till fakturarad
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-4 items-end">
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Meddelande på fakturan (valfritt)
                  </label>
                  <textarea
                    rows={2}
                    value={notes}
                    onChange={(e) => setNotes(e.target.value)}
                    placeholder="t.ex. Tack för uppdraget!"
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div className="bg-zinc-950/70 border border-zinc-800 rounded-xl p-4 space-y-1 text-sm">
                  <div className="flex justify-between text-zinc-400">
                    <span>Netto (exkl. moms)</span>
                    <span className="font-mono">{formatSEK(draftTotals.net / 100)}</span>
                  </div>
                  <div className="flex justify-between text-zinc-400">
                    <span>Moms</span>
                    <span className="font-mono">{formatSEK(draftTotals.vat / 100)}</span>
                  </div>
                  <div className="flex justify-between font-bold text-white pt-1.5 border-t border-zinc-800 text-base">
                    <span>Att betala</span>
                    <span className="font-mono text-emerald-400">
                      {formatSEK(draftTotals.total / 100)}
                    </span>
                  </div>
                </div>
              </div>

              {createInvMutation.isError && (
                <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl p-3 flex items-center gap-2">
                  <AlertCircle size={15} /> {String(createInvMutation.error)}
                </div>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setShowCreateInvoice(false)}
                  className="px-4 py-2 bg-zinc-800 text-zinc-300 rounded-xl text-sm"
                >
                  Avbryt
                </button>
                <button
                  type="submit"
                  disabled={!customerId || createInvMutation.isPending}
                  className="px-5 py-2 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white rounded-xl text-sm font-semibold"
                >
                  {createInvMutation.isPending ? 'Skapar...' : 'Skapa faktura & Visa PDF'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* MARK PAID & AUTO-BOOK MODAL */}
      {payingInvoice && (
        <div className="fixed inset-0 bg-zinc-950/85 backdrop-blur-sm z-50 flex items-center justify-center p-4">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-md w-full p-6 space-y-4 shadow-2xl">
            <h3 className="text-lg font-bold text-white">
              Markera faktura #{payingInvoice.invoiceNumber} som betald
            </h3>
            <p className="text-xs text-zinc-400">
              Belopp: <strong className="text-white">{formatSEK(payingInvoice.total)}</strong> —{' '}
              {payingInvoice.customer.name}
            </p>
            <div>
              <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                Betalningsdatum
              </label>
              <input
                type="date"
                value={paidDate}
                onChange={(e) => setPaidDate(e.target.value)}
                className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white [color-scheme:dark]"
              />
            </div>
            <label className="flex items-start gap-2.5 text-xs text-zinc-300 bg-emerald-500/10 border border-emerald-500/20 rounded-xl p-3">
              <input
                type="checkbox"
                checked={autoBookPayment}
                onChange={(e) => setAutoBookPayment(e.target.checked)}
                className="mt-0.5"
              />
              <span>
                <strong>Bokför inbetalningen automatiskt</strong> (skapar balanserat verifikat i
                serie KU mot 1930, 3001–3004 och utgående moms 2611–2631)
              </span>
            </label>
            {payMutation.isError && (
              <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl p-3">
                {String(payMutation.error)}
              </div>
            )}
            <div className="flex justify-end gap-2 pt-2">
              <button
                onClick={() => setPayingInvoice(null)}
                className="px-4 py-2 bg-zinc-800 text-zinc-300 rounded-xl text-sm"
              >
                Avbryt
              </button>
              <button
                onClick={() => payMutation.mutate()}
                disabled={payMutation.isPending}
                className="px-4 py-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl text-sm font-semibold"
              >
                {payMutation.isPending ? 'Bokför...' : 'Bekräfta betalning'}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* CREATE CUSTOMER MODAL */}
      {showCreateCustomer && (
        <div className="fixed inset-0 bg-zinc-950/85 backdrop-blur-sm z-[60] flex items-center justify-center p-4">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-lg w-full overflow-hidden shadow-2xl">
            <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
              <h2 className="text-lg font-bold text-white">Ny kund</h2>
              <button
                onClick={() => setShowCreateCustomer(false)}
                className="text-zinc-400 hover:text-white"
              >
                <X size={18} />
              </button>
            </div>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                createCustMutation.mutate(custForm);
              }}
              className="p-6 space-y-3.5"
            >
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div className="sm:col-span-2">
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Kundnamn / Företag *
                  </label>
                  <input
                    type="text"
                    required
                    value={custForm.name}
                    onChange={(e) => setCustForm({ ...custForm, name: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Org.nr
                  </label>
                  <input
                    type="text"
                    value={custForm.orgNumber}
                    onChange={(e) => setCustForm({ ...custForm, orgNumber: e.target.value })}
                    placeholder="556xxx-xxxx"
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    E-post
                  </label>
                  <input
                    type="email"
                    value={custForm.email}
                    onChange={(e) => setCustForm({ ...custForm, email: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div className="sm:col-span-2">
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Adress
                  </label>
                  <input
                    type="text"
                    value={custForm.address}
                    onChange={(e) => setCustForm({ ...custForm, address: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Postnummer
                  </label>
                  <input
                    type="text"
                    value={custForm.postalCode}
                    onChange={(e) => setCustForm({ ...custForm, postalCode: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Ort
                  </label>
                  <input
                    type="text"
                    value={custForm.city}
                    onChange={(e) => setCustForm({ ...custForm, city: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Er referens
                  </label>
                  <input
                    type="text"
                    value={custForm.reference}
                    onChange={(e) => setCustForm({ ...custForm, reference: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1">
                    Betalningsvillkor (dagar)
                  </label>
                  <input
                    type="number"
                    min={0}
                    value={custForm.paymentTermsDays}
                    onChange={(e) =>
                      setCustForm({ ...custForm, paymentTermsDays: Number(e.target.value) })
                    }
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                  />
                </div>
              </div>

              <div className="flex justify-end gap-2 pt-3">
                <button
                  type="button"
                  onClick={() => setShowCreateCustomer(false)}
                  className="px-4 py-2 bg-zinc-800 text-zinc-300 rounded-xl text-sm"
                >
                  Avbryt
                </button>
                <button
                  type="submit"
                  disabled={createCustMutation.isPending}
                  className="px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold"
                >
                  Spara kund
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* A4 SWEDISH INVOICE PRINT / PDF VIEW */}
      <InvoicePrintModal invoice={printInvoice} onClose={() => setPrintInvoice(null)} />
    </div>
  );
}
