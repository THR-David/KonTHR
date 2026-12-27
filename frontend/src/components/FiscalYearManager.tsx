import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  carryForwardBalances,
  closeFiscalYear,
  createFiscalYear,
  deleteFiscalYear,
  getFiscalYears,
  setActiveFiscalYear,
} from '../api/client';
import type { NewFiscalYear } from '../types/models';
import { Calendar, Plus, Lock, CheckCircle2, ArrowRight, Trash2, X } from 'lucide-react';

export default function FiscalYearManager() {
  const queryClient = useQueryClient();
  const [showCreateModal, setShowCreateModal] = useState(false);
  const [formData, setFormData] = useState<NewFiscalYear>({
    startDate: `${new Date().getFullYear()}-01-01`,
    endDate: `${new Date().getFullYear()}-12-31`,
    description: `Räkenskapsår ${new Date().getFullYear()}`,
    isActive: true,
  });

  const [carryFromId, setCarryFromId] = useState<number>(0);
  const [carryToId, setCarryToId] = useState<number>(0);
  const [carryMsg, setCarryMsg] = useState<string | null>(null);

  const { data: fiscalYears = [], isLoading } = useQuery({
    queryKey: ['fiscalYears'],
    queryFn: getFiscalYears,
  });

  const createMutation = useMutation({
    mutationFn: createFiscalYear,
    onSuccess: () => {
      queryClient.invalidateQueries();
      setShowCreateModal(false);
    },
  });

  const setActiveMutation = useMutation({
    mutationFn: setActiveFiscalYear,
    onSuccess: () => queryClient.invalidateQueries(),
  });

  const closeMutation = useMutation({
    mutationFn: closeFiscalYear,
    onSuccess: () => queryClient.invalidateQueries(),
  });

  const deleteMutation = useMutation({
    mutationFn: deleteFiscalYear,
    onSuccess: () => queryClient.invalidateQueries(),
  });

  const carryMutation = useMutation({
    mutationFn: () => carryForwardBalances(carryFromId, carryToId),
    onSuccess: (res) => {
      queryClient.invalidateQueries();
      setCarryMsg(
        `Överförde ${res.transferredAccounts} balanskonton (inkl. årets resultat till 2010) som ingående balanser!`,
      );
    },
    onError: (err) => setCarryMsg(`Fel: ${String(err)}`),
  });

  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div className="flex items-center gap-3">
          <div className="p-2.5 bg-zinc-900 rounded-xl text-blue-400 border border-zinc-800">
            <Calendar size={20} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-white">Räkenskapsår</h1>
            <p className="text-xs text-zinc-400">{fiscalYears.length} räkenskapsår registrerade</p>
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

      {/* Year-end Carry Forward Opening Balances */}
      {fiscalYears.length >= 2 && (
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-4">
          <div>
            <h2 className="text-base font-bold text-white">
              Överför utgående balanser → Ingående balanser (#IB)
            </h2>
            <p className="text-xs text-zinc-400 mt-1">
              Beräknar utgående balanser för alla balanskonton (1000–2999) och bokför årets resultat
              mot 2010 (Eget kapital) som ingående balanser i nästa räkenskapsår.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-3">
            <select
              value={carryFromId}
              onChange={(e) => setCarryFromId(Number(e.target.value))}
              className="bg-zinc-800 border border-zinc-700 rounded-xl px-3.5 py-2 text-sm text-white"
            >
              <option value={0}>Från räkenskapsår...</option>
              {fiscalYears.map((fy) => (
                <option key={fy.id} value={fy.id}>
                  {fy.description}
                </option>
              ))}
            </select>

            <ArrowRight size={16} className="text-zinc-500" />

            <select
              value={carryToId}
              onChange={(e) => setCarryToId(Number(e.target.value))}
              className="bg-zinc-800 border border-zinc-700 rounded-xl px-3.5 py-2 text-sm text-white"
            >
              <option value={0}>Till räkenskapsår...</option>
              {fiscalYears
                .filter((fy) => !fy.isClosed)
                .map((fy) => (
                  <option key={fy.id} value={fy.id}>
                    {fy.description}
                  </option>
                ))}
            </select>

            <button
              onClick={() => carryMutation.mutate()}
              disabled={!carryFromId || !carryToId || carryFromId === carryToId || carryMutation.isPending}
              className="px-4 py-2 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white rounded-xl text-sm font-semibold"
            >
              {carryMutation.isPending ? 'Överför...' : 'Överför balanser'}
            </button>
          </div>

          {carryMsg && (
            <div className="text-xs text-emerald-300 bg-emerald-500/10 border border-emerald-500/20 rounded-xl p-3">
              {carryMsg}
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
