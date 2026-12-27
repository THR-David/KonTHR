import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  bookYearEndResult,
  carryForwardBalances,
  closeFiscalYear,
  createFiscalYear,
  deleteFiscalYear,
  getFiscalYearClosingStatus,
  getFiscalYears,
  rolloverNewYearEquity,
  setActiveFiscalYear,
} from '../api/client';
import type { NewFiscalYear } from '../types/models';
import { formatSEK } from '../utils/templates';
import {
  Calendar,
  Plus,
  Lock,
  CheckCircle2,
  ArrowRight,
  Trash2,
  X,
  AlertTriangle,
  Sparkles,
  RefreshCw,
  ClipboardCheck,
  Info,
} from 'lucide-react';

export default function FiscalYearManager() {
  const queryClient = useQueryClient();
  const [showCreateModal, setShowCreateModal] = useState(false);
  const [formData, setFormData] = useState<NewFiscalYear>({
    startDate: `${new Date().getFullYear()}-01-01`,
    endDate: `${new Date().getFullYear()}-12-31`,
    description: `Räkenskapsår ${new Date().getFullYear()}`,
    isActive: true,
  });

  const [selectedClosingFyId, setSelectedClosingFyId] = useState<number>(0);
  const [carryToId, setCarryToId] = useState<number>(0);
  const [wizardMsg, setWizardMsg] = useState<{ type: 'ok' | 'err'; text: string } | null>(null);

  const { data: fiscalYears = [], isLoading } = useQuery({
    queryKey: ['fiscalYears'],
    queryFn: getFiscalYears,
  });

  // Default selected fiscal year for the Bokslut & Nyår guide to the active year
  useEffect(() => {
    if (selectedClosingFyId === 0 && fiscalYears.length > 0) {
      const active = fiscalYears.find((f) => f.isActive) ?? fiscalYears[0];
      setSelectedClosingFyId(active.id);
    }
  }, [fiscalYears, selectedClosingFyId]);

  // Suggest next fiscal year automatically for carry-forward
  useEffect(() => {
    if (!selectedClosingFyId || fiscalYears.length < 2) return;
    const current = fiscalYears.find((f) => f.id === selectedClosingFyId);
    if (!current) return;
    const nextFy = fiscalYears.find(
      (f) => f.id !== current.id && f.startDate > current.endDate && !f.isClosed,
    );
    if (nextFy) {
      setCarryToId(nextFy.id);
    } else if (carryToId === selectedClosingFyId) {
      setCarryToId(0);
    }
  }, [selectedClosingFyId, fiscalYears, carryToId]);

  const { data: closingStatus, isFetching: closingLoading } = useQuery({
    queryKey: ['closingStatus', selectedClosingFyId],
    queryFn: () => getFiscalYearClosingStatus(selectedClosingFyId),
    enabled: selectedClosingFyId > 0,
  });

  const createMutation = useMutation({
    mutationFn: createFiscalYear,
    onSuccess: (created) => {
      queryClient.invalidateQueries();
      setShowCreateModal(false);
      setSelectedClosingFyId(created.id);
    },
  });

  const setActiveMutation = useMutation({
    mutationFn: setActiveFiscalYear,
    onSuccess: () => queryClient.invalidateQueries(),
  });

  const closeMutation = useMutation({
    mutationFn: closeFiscalYear,
    onSuccess: () => {
      queryClient.invalidateQueries();
      setWizardMsg({
        type: 'ok',
        text: 'Räkenskapsåret har låsts och stängts enligt Bokföringslagen.',
      });
    },
    onError: (err) => setWizardMsg({ type: 'err', text: String(err) }),
  });

  const deleteMutation = useMutation({
    mutationFn: deleteFiscalYear,
    onSuccess: () => queryClient.invalidateQueries(),
  });

  const bookResultMutation = useMutation({
    mutationFn: () => bookYearEndResult(selectedClosingFyId),
    onSuccess: (ver) => {
      queryClient.invalidateQueries();
      setWizardMsg({
        type: 'ok',
        text: `Årets resultat bokfört som verifikat ${ver.series}${ver.number} (${ver.transactionDate}) mot konto 8999 och 2019!`,
      });
    },
    onError: (err) => setWizardMsg({ type: 'err', text: String(err) }),
  });

  const carryMutation = useMutation({
    mutationFn: () => carryForwardBalances(selectedClosingFyId, carryToId),
    onSuccess: (res) => {
      queryClient.invalidateQueries();
      setWizardMsg({
        type: 'ok',
        text: `Överförde ${res.transferredAccounts} balanskonton (1000–2999) som ingående balanser (#IB) till det nya räkenskapsåret!`,
      });
    },
    onError: (err) => setWizardMsg({ type: 'err', text: String(err) }),
  });

  const rolloverMutation = useMutation({
    mutationFn: () => rolloverNewYearEquity(selectedClosingFyId),
    onSuccess: (ver) => {
      queryClient.invalidateQueries();
      setWizardMsg({
        type: 'ok',
        text: `Nyårsomföring skapad som verifikat ${ver.series}${ver.number} (${ver.transactionDate})! Konton 2011–2019 är nu nollställda mot 2010 Eget kapital.`,
      });
    },
    onError: (err) => setWizardMsg({ type: 'err', text: String(err) }),
  });

  const selectedFy = fiscalYears.find((f) => f.id === selectedClosingFyId);

  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div className="flex items-center gap-3">
          <div className="p-2.5 bg-zinc-900 rounded-xl text-blue-400 border border-zinc-800">
            <Calendar size={20} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-white">Räkenskapsår & Årsbokslut</h1>
            <p className="text-xs text-zinc-400">
              {fiscalYears.length} räkenskapsår registrerade — hantera bokslut, balansöverföring och
              nyårsomföring
            </p>
          </div>
        </div>

        <button
          onClick={() => setShowCreateModal(true)}
          className="flex items-center gap-2 px-4 py-2.5 bg-blue-600 hover:bg-blue-500 text-white rounded-xl font-semibold text-sm transition-colors"
        >
          <Plus size={16} /> Nytt räkenskapsår
        </button>
      </div>

      {/* Fiscal Years Table */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
        {isLoading ? (
          <div className="p-10 text-center text-zinc-500 text-sm">Laddar...</div>
        ) : (
          <table className="w-full text-left">
            <thead className="bg-zinc-800/40 border-b border-zinc-800 text-[11px] uppercase text-zinc-400">
              <tr>
                <th className="px-6 py-3.5">Beskrivning</th>
                <th className="px-6 py-3.5">Period</th>
                <th className="px-6 py-3.5">Status</th>
                <th className="px-6 py-3.5 text-right">Åtgärder</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-800/60">
              {fiscalYears.map((fy) => (
                <tr key={fy.id} className="hover:bg-zinc-800/30">
                  <td className="px-6 py-4 text-sm font-semibold text-white">{fy.description}</td>
                  <td className="px-6 py-4 text-sm font-mono text-zinc-400">
                    {fy.startDate} — {fy.endDate}
                  </td>
                  <td className="px-6 py-4">
                    <div className="flex items-center gap-2">
                      {fy.isActive && (
                        <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium bg-emerald-500/15 text-emerald-400 border border-emerald-500/20">
                          <CheckCircle2 size={12} /> Aktivt
                        </span>
                      )}
                      {fy.isClosed && (
                        <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium bg-amber-500/15 text-amber-400 border border-amber-500/20">
                          <Lock size={12} /> Stängt
                        </span>
                      )}
                      {!fy.isActive && !fy.isClosed && (
                        <span className="text-xs text-zinc-500">Öppet</span>
                      )}
                    </div>
                  </td>
                  <td className="px-6 py-4 text-right space-x-3 text-xs font-medium">
                    <button
                      onClick={() => {
                        setSelectedClosingFyId(fy.id);
                        setWizardMsg(null);
                      }}
                      className={
                        selectedClosingFyId === fy.id
                          ? 'text-emerald-400 font-semibold'
                          : 'text-zinc-400 hover:text-white'
                      }
                    >
                      Bokslut & Nyår
                    </button>
                    {!fy.isActive && (
                      <button
                        onClick={() => setActiveMutation.mutate(fy.id)}
                        className="text-blue-400 hover:text-blue-300"
                      >
                        Aktivera
                      </button>
                    )}
                    {!fy.isClosed && (
                      <button
                        onClick={() => {
                          if (
                            confirm(
                              `Stänga ${fy.description}? Alla verifikat i året låses och inga nya kan skapas.`,
                            )
                          ) {
                            closeMutation.mutate(fy.id);
                          }
                        }}
                        className="text-amber-400 hover:text-amber-300"
                      >
                        Lås & stäng år
                      </button>
                    )}
                    <button
                      onClick={() => {
                        if (confirm(`Ta bort ${fy.description}?`)) deleteMutation.mutate(fy.id);
                      }}
                      className="text-zinc-500 hover:text-red-400 inline-flex items-center"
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

      {/* Guided Årsbokslut & Nyår (Enskild Firma) */}
      {fiscalYears.length > 0 && (
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-6">
          <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 border-b border-zinc-800 pb-4">
            <div className="flex items-start gap-3">
              <div className="p-2 bg-blue-500/10 text-blue-400 rounded-xl border border-blue-500/20">
                <ClipboardCheck size={20} />
              </div>
              <div>
                <h2 className="text-base font-bold text-white">
                  Guide: Årsbokslut & Nyårsomföring (Enskild Firma)
                </h2>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Valfria snabbverktyg för årsavslut och nytt år — du har alltid full kontroll över
                  varje steg.
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2">
              <span className="text-xs text-zinc-400">Valt år:</span>
              <select
                value={selectedClosingFyId}
                onChange={(e) => {
                  setSelectedClosingFyId(Number(e.target.value));
                  setWizardMsg(null);
                }}
                className="bg-zinc-800 border border-zinc-700 rounded-xl px-3.5 py-2 text-sm text-white font-medium"
              >
                {fiscalYears.map((fy) => (
                  <option key={fy.id} value={fy.id}>
                    {fy.description} ({fy.startDate.slice(0, 4)})
                  </option>
                ))}
              </select>
            </div>
          </div>

          {wizardMsg && (
            <div
              className={`rounded-xl px-4 py-3 text-xs flex items-center gap-2 border ${
                wizardMsg.type === 'ok'
                  ? 'bg-emerald-500/10 border-emerald-500/20 text-emerald-300'
                  : 'bg-red-500/10 border-red-500/20 text-red-300'
              }`}
            >
              {wizardMsg.type === 'ok' ? <CheckCircle2 size={15} /> : <AlertTriangle size={15} />}
              <span>{wizardMsg.text}</span>
            </div>
          )}

          {closingLoading || !closingStatus ? (
            <div className="py-8 text-center text-zinc-500 text-sm">Kontrollerar bokföringen...</div>
          ) : (
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
              {/* Step 1: Checklist */}
              <div className="bg-zinc-950/60 border border-zinc-800 rounded-xl p-5 space-y-3">
                <div className="flex items-center justify-between">
                  <h3 className="text-sm font-bold text-white">1. Kontrollista inför bokslut</h3>
                  <span className="text-[11px] font-mono text-zinc-500">
                    {closingStatus.verifierCount} verifikat
                  </span>
                </div>

                <div className="space-y-2 text-xs">
                  {/* Balanced check */}
                  <div className="flex items-start gap-2.5 p-2.5 rounded-lg bg-zinc-900/70 border border-zinc-800/70">
                    {closingStatus.unbalancedVerifiers === 0 ? (
                      <CheckCircle2 size={15} className="text-emerald-400 shrink-0 mt-0.5" />
                    ) : (
                      <AlertTriangle size={15} className="text-red-400 shrink-0 mt-0.5" />
                    )}
                    <div>
                      <div className="font-medium text-zinc-200">
                        {closingStatus.unbalancedVerifiers === 0
                          ? 'Alla verifikat är i balans (Debet = Kredit)'
                          : `${closingStatus.unbalancedVerifiers} obalanserade verifikat hittades`}
                      </div>
                    </div>
                  </div>

                  {/* Open VAT accounts */}
                  <div className="flex items-start gap-2.5 p-2.5 rounded-lg bg-zinc-900/70 border border-zinc-800/70">
                    {closingStatus.openVatAccounts.length === 0 ? (
                      <CheckCircle2 size={15} className="text-emerald-400 shrink-0 mt-0.5" />
                    ) : (
                      <AlertTriangle size={15} className="text-amber-400 shrink-0 mt-0.5" />
                    )}
                    <div className="flex-1">
                      <div className="font-medium text-zinc-200">
                        {closingStatus.openVatAccounts.length === 0
                          ? 'Momskonton (2610–2649) är nollställda mot 2650'
                          : `${closingStatus.openVatAccounts.length} momskonton har kvarvarande saldo`}
                      </div>
                      {closingStatus.openVatAccounts.length > 0 && (
                        <div className="text-zinc-400 mt-1 space-y-0.5">
                          {closingStatus.openVatAccounts.map((a) => (
                            <div key={a.accountNumber} className="flex justify-between font-mono">
                              <span>
                                {a.accountNumber} {a.accountName}
                              </span>
                              <span>{formatSEK(a.balance)}</span>
                            </div>
                          ))}
                          <div className="text-[11px] text-amber-300/90 pt-1">
                            Tips: Gå till Rapporter → Momsrapport och klicka &quot;Bokför
                            momsavslut&quot;.
                          </div>
                        </div>
                      )}
                    </div>
                  </div>

                  {/* Unbooked mileage */}
                  <div className="flex items-start gap-2.5 p-2.5 rounded-lg bg-zinc-900/70 border border-zinc-800/70">
                    {closingStatus.unbookedMileageCount === 0 ? (
                      <CheckCircle2 size={15} className="text-emerald-400 shrink-0 mt-0.5" />
                    ) : (
                      <AlertTriangle size={15} className="text-amber-400 shrink-0 mt-0.5" />
                    )}
                    <div>
                      <div className="font-medium text-zinc-200">
                        {closingStatus.unbookedMileageCount === 0
                          ? 'Inga obokförda körjournalsresor'
                          : `${closingStatus.unbookedMileageCount} obokförda resor i Körjournalen`}
                      </div>
                    </div>
                  </div>

                  {/* Fixed assets reminder */}
                  {closingStatus.fixedAssets.length > 0 && (
                    <div className="flex items-start gap-2.5 p-2.5 rounded-lg bg-blue-500/5 border border-blue-500/20">
                      <Info size={15} className="text-blue-400 shrink-0 mt-0.5" />
                      <div className="flex-1">
                        <div className="font-medium text-blue-200">
                          Inventarier / Anläggningar (1100–1299) — kontrollera avskrivningar
                        </div>
                        <div className="text-zinc-400 mt-1 space-y-0.5">
                          {closingStatus.fixedAssets.map((a) => (
                            <div key={a.accountNumber} className="flex justify-between font-mono">
                              <span>
                                {a.accountNumber} {a.accountName}
                              </span>
                              <span>{formatSEK(a.balance)}</span>
                            </div>
                          ))}
                        </div>
                      </div>
                    </div>
                  )}
                </div>
              </div>

              {/* Step 2: Book Year-End Result (8999 <-> 2019) */}
              <div className="bg-zinc-950/60 border border-zinc-800 rounded-xl p-5 flex flex-col justify-between space-y-4">
                <div className="space-y-2">
                  <div className="flex items-center justify-between">
                    <h3 className="text-sm font-bold text-white">
                      2. Bokför årets resultat (8999 ↔ 2019)
                    </h3>
                    {closingStatus.resultAlreadyBooked && (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-emerald-500/15 text-emerald-400 border border-emerald-500/20">
                        <CheckCircle2 size={11} /> Bokfört
                      </span>
                    )}
                  </div>
                  <p className="text-xs text-zinc-400">
                    På årets sista dag ({closingStatus.fiscalYear.endDate}) bokförs årets
                    vinst/förlust mot <span className="font-mono text-zinc-300">8999</span> (Årets
                    resultat) och <span className="font-mono text-zinc-300">2019</span> (Årets
                    resultat i eget kapital).
                  </p>

                  <div className="p-3.5 rounded-xl bg-zinc-900 border border-zinc-800 flex items-center justify-between">
                    <span className="text-xs text-zinc-400">Beräknat årsresultat (3000–8998)</span>
                    <span
                      className={`text-lg font-bold font-mono ${
                        closingStatus.netIncome >= 0 ? 'text-emerald-400' : 'text-red-400'
                      }`}
                    >
                      {formatSEK(closingStatus.netIncome)}
                    </span>
                  </div>
                </div>

                <button
                  onClick={() => {
                    if (
                      confirm(
                        `Bokföra årets resultat (${formatSEK(closingStatus.netIncome)}) på ${closingStatus.fiscalYear.endDate} mot konto 8999 och 2019?`,
                      )
                    ) {
                      bookResultMutation.mutate();
                    }
                  }}
                  disabled={
                    closingStatus.resultAlreadyBooked ||
                    closingStatus.fiscalYear.isClosed ||
                    Math.abs(closingStatus.netIncome) < 0.01 ||
                    bookResultMutation.isPending
                  }
                  className="w-full flex items-center justify-center gap-2 px-4 py-2.5 bg-blue-600 hover:bg-blue-500 disabled:opacity-40 text-white rounded-xl text-xs font-semibold transition-colors"
                >
                  <Sparkles size={14} />
                  {closingStatus.resultAlreadyBooked
                    ? 'Årets resultat är redan bokfört'
                    : bookResultMutation.isPending
                      ? 'Bokför resultat...'
                      : `Bokför årets resultat (${closingStatus.fiscalYear.endDate})`}
                </button>
              </div>

              {/* Step 3: Carry Forward Balances (#IB) & Close Year */}
              <div className="bg-zinc-950/60 border border-zinc-800 rounded-xl p-5 flex flex-col justify-between space-y-4">
                <div className="space-y-2">
                  <h3 className="text-sm font-bold text-white">
                    3. Överför utgående balanser (#IB) till nästa år
                  </h3>
                  <p className="text-xs text-zinc-400">
                    För över utgående saldon på alla balanskonton (
                    <span className="font-mono text-zinc-300">1000–2999</span>) till nästa års
                    ingående balanser. Resultatkonton (
                    <span className="font-mono text-zinc-300">3000–8999</span>) börjar alltid på
                    0,00 kr i det nya året automatiskt.
                  </p>

                  {fiscalYears.length < 2 ? (
                    <div className="text-xs text-amber-300 bg-amber-500/10 border border-amber-500/20 rounded-lg p-3">
                      Skapa först nästa räkenskapsår (knappen &quot;Nytt räkenskapsår&quot; uppe till
                      höger) för att kunna föra över ingående balanser.
                    </div>
                  ) : (
                    <div className="flex items-center gap-2 pt-1">
                      <span className="text-xs text-zinc-400 shrink-0">
                        {selectedFy?.description}
                      </span>
                      <ArrowRight size={14} className="text-zinc-500 shrink-0" />
                      <select
                        value={carryToId}
                        onChange={(e) => setCarryToId(Number(e.target.value))}
                        className="flex-1 bg-zinc-800 border border-zinc-700 rounded-xl px-3 py-2 text-xs text-white"
                      >
                        <option value={0}>Välj nästa räkenskapsår...</option>
                        {fiscalYears
                          .filter((fy) => fy.id !== selectedClosingFyId && !fy.isClosed)
                          .map((fy) => (
                            <option key={fy.id} value={fy.id}>
                              {fy.description}
                            </option>
                          ))}
                      </select>
                    </div>
                  )}
                </div>

                <div className="flex items-center gap-2">
                  <button
                    onClick={() => carryMutation.mutate()}
                    disabled={!carryToId || carryToId === selectedClosingFyId || carryMutation.isPending}
                    className="flex-1 flex items-center justify-center gap-2 px-4 py-2.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white rounded-xl text-xs font-semibold transition-colors"
                  >
                    <ArrowRight size={14} />
                    {carryMutation.isPending ? 'Överför...' : 'Överför balanser (#IB)'}
                  </button>

                  {!closingStatus.fiscalYear.isClosed && (
                    <button
                      onClick={() => {
                        if (
                          confirm(
                            `Låsa och stänga ${closingStatus.fiscalYear.description}? Alla verifikat låses permanent.`,
                          )
                        ) {
                          closeMutation.mutate(selectedClosingFyId);
                        }
                      }}
                      className="px-3.5 py-2.5 bg-zinc-800 hover:bg-amber-500/20 text-amber-400 border border-zinc-700 hover:border-amber-500/30 rounded-xl text-xs font-semibold flex items-center gap-1.5"
                      title="Lås & stäng detta räkenskapsår"
                    >
                      <Lock size={13} /> Lås år
                    </button>
                  )}
                </div>
              </div>

              {/* Step 4: Start-of-Year Equity Rollover (2011–2019 -> 2010) */}
              <div className="bg-zinc-950/60 border border-zinc-800 rounded-xl p-5 flex flex-col justify-between space-y-4">
                <div className="space-y-2">
                  <div className="flex items-center justify-between">
                    <h3 className="text-sm font-bold text-white">
                      4. Nyårsomföring: Nollställ 2011–2019 → 2010
                    </h3>
                    {closingStatus.equitySubAccounts.length === 0 && (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-emerald-500/15 text-emerald-400 border border-emerald-500/20">
                        <CheckCircle2 size={11} /> Nollställt
                      </span>
                    )}
                  </div>
                  <p className="text-xs text-zinc-400">
                    I början av ett <strong>nytt räkenskapsår</strong> ({closingStatus.fiscalYear.startDate})
                    nollställer man fjolårets egna uttag, insättningar, skatt och årets resultat (
                    <span className="font-mono text-zinc-300">2011–2019</span>) mot{' '}
                    <span className="font-mono text-zinc-300">2010 Eget kapital</span> så att det
                    nya året börjar rent på 0,00 kr.
                  </p>

                  {closingStatus.equitySubAccounts.length > 0 ? (
                    <div className="p-3 rounded-xl bg-zinc-900 border border-zinc-800 space-y-1 text-xs">
                      {closingStatus.equitySubAccounts.map((a) => (
                        <div key={a.accountNumber} className="flex justify-between font-mono">
                          <span className="text-zinc-300">
                            {a.accountNumber} {a.accountName}
                          </span>
                          <span className="text-white">{formatSEK(a.balance)}</span>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="p-3 rounded-xl bg-zinc-900/50 border border-zinc-800/60 text-xs text-zinc-500">
                      Inga öppna saldon på 2011, 2012, 2013, 2017, 2018 eller 2019 i{' '}
                      {closingStatus.fiscalYear.description}.
                    </div>
                  )}
                </div>

                <button
                  onClick={() => {
                    if (
                      confirm(
                        `Skapa nyårsomföring på ${closingStatus.fiscalYear.startDate} som nollställer ${closingStatus.equitySubAccounts.map((a) => a.accountNumber).join(', ')} mot 2010 Eget kapital?`,
                      )
                    ) {
                      rolloverMutation.mutate();
                    }
                  }}
                  disabled={
                    closingStatus.equitySubAccounts.length === 0 ||
                    closingStatus.fiscalYear.isClosed ||
                    rolloverMutation.isPending
                  }
                  className="w-full flex items-center justify-center gap-2 px-4 py-2.5 bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white rounded-xl text-xs font-semibold transition-colors"
                >
                  <RefreshCw size={14} />
                  {rolloverMutation.isPending
                    ? 'Skapar omföring...'
                    : `Nollställ 2011–2019 → 2010 (${closingStatus.fiscalYear.startDate})`}
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Create Modal */}
      {showCreateModal && (
        <div className="fixed inset-0 bg-zinc-950/80 backdrop-blur-sm flex items-center justify-center p-4 z-50">
          <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-md w-full overflow-hidden shadow-2xl">
            <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
              <h2 className="text-lg font-bold text-white">Nytt räkenskapsår</h2>
              <button
                onClick={() => setShowCreateModal(false)}
                className="text-zinc-400 hover:text-white"
              >
                <X size={18} />
              </button>
            </div>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                createMutation.mutate(formData);
              }}
              className="p-6 space-y-4"
            >
              <div>
                <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                  Beskrivning
                </label>
                <input
                  type="text"
                  required
                  value={formData.description}
                  onChange={(e) => setFormData({ ...formData, description: e.target.value })}
                  className="w-full px-3.5 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Startdatum
                  </label>
                  <input
                    type="date"
                    required
                    value={formData.startDate}
                    onChange={(e) => setFormData({ ...formData, startDate: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white [color-scheme:dark]"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                    Slutdatum
                  </label>
                  <input
                    type="date"
                    required
                    value={formData.endDate}
                    onChange={(e) => setFormData({ ...formData, endDate: e.target.value })}
                    className="w-full px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white [color-scheme:dark]"
                  />
                </div>
              </div>
              <label className="flex items-center gap-2 text-sm text-zinc-300">
                <input
                  type="checkbox"
                  checked={!!formData.isActive}
                  onChange={(e) => setFormData({ ...formData, isActive: e.target.checked })}
                />
                Aktivera direkt
              </label>

              {createMutation.isError && (
                <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl p-3">
                  {String(createMutation.error)}
                </div>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setShowCreateModal(false)}
                  className="px-4 py-2 bg-zinc-800 text-zinc-300 rounded-xl text-sm"
                >
                  Avbryt
                </button>
                <button
                  type="submit"
                  disabled={createMutation.isPending}
                  className="px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold"
                >
                  Skapa
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
