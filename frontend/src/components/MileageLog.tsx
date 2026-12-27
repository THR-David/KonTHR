import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  bookMileageTrips,
  createMileageTrip,
  deleteMileageTrip,
  getActiveFiscalYear,
  getMileageTrips,
} from '../api/client';
import { downloadCsv, formatSEK } from '../utils/templates';
import { Car, Plus, Trash2, CheckCircle2, Download, Sparkles } from 'lucide-react';

export default function MileageLog() {
  const queryClient = useQueryClient();
  const today = new Date().toISOString().split('T')[0];

  const [tripDate, setTripDate] = useState(today);
  const [fromLocation, setFromLocation] = useState('');
  const [toLocation, setToLocation] = useState('');
  const [purpose, setPurpose] = useState('');
  const [distanceKm, setDistanceKm] = useState('');
  const [ratePerMil, setRatePerMil] = useState('25');
  const [notice, setNotice] = useState<string | null>(null);

  const { data: activeFy } = useQuery({
    queryKey: ['activeFiscalYear'],
    queryFn: getActiveFiscalYear,
  });

  const { data: trips = [], isLoading } = useQuery({
    queryKey: ['mileageTrips', activeFy?.id],
    queryFn: () => getMileageTrips(activeFy?.id),
  });

  const createMutation = useMutation({
    mutationFn: () =>
      createMileageTrip({
        fiscalYearId: activeFy?.id ?? null,
        tripDate,
        fromLocation,
        toLocation,
        purpose,
        distanceKm: parseFloat(distanceKm.replace(',', '.')),
        ratePerMil: parseFloat(ratePerMil.replace(',', '.')) || 25,
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['mileageTrips'] });
      setFromLocation('');
      setToLocation('');
      setPurpose('');
      setDistanceKm('');
    },
  });

  const deleteMutation = useMutation({
    mutationFn: deleteMileageTrip,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['mileageTrips'] }),
  });

  const bookMutation = useMutation({
    mutationFn: () => {
      const fyEnd = activeFy?.endDate || today;
      const bookingDate = today <= fyEnd && today >= (activeFy?.startDate || '') ? today : fyEnd;
      return bookMileageTrips({
        fiscalYearId: activeFy!.id,
        bookingDate,
      });
    },
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ['mileageTrips'] });
      queryClient.invalidateQueries({ queryKey: ['verifiers'] });
      queryClient.invalidateQueries({ queryKey: ['incomeStatement'] });
      queryClient.invalidateQueries({ queryKey: ['balanceSheet'] });
      setNotice(
        `Bokförde ${res.bookedTrips} resor (${formatSEK(res.totalAmount)}) som nytt verifikat (5800 / 2018)!`,
      );
    },
  });

  const unbookedTrips = trips.filter((t) => !t.verifierId);
  const unbookedTotal = unbookedTrips.reduce((s, t) => s + t.amount, 0);
  const totalKm = trips.reduce((s, t) => s + t.distanceKm, 0);
  const totalAmount = trips.reduce((s, t) => s + t.amount, 0);

  const handleExportCsv = () => {
    downloadCsv(
      `korjournal_${activeFy?.startDate.slice(0, 4) || 'export'}.csv`,
      ['Datum', 'Från', 'Till', 'Ändamål', 'Km', 'Mil', 'Kr/mil', 'Belopp (SEK)', 'Bokförd'],
      trips.map((t) => [
        t.tripDate,
        t.fromLocation,
        t.toLocation,
        t.purpose,
        t.distanceKm,
        (t.distanceKm / 10).toFixed(1),
        t.ratePerMil.toFixed(2),
        t.amount.toFixed(2),
        t.verifierId ? 'Ja' : 'Nej',
      ]),
    );
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div className="flex items-center gap-3">
          <div className="p-2.5 bg-zinc-900 rounded-xl text-blue-400 border border-zinc-800">
            <Car size={20} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-white">Körjournal (Milersättning)</h1>
            <p className="text-xs text-zinc-400">
              Logga tjänsteresor med privat bil (Skatteverkets schablon: 25 kr/mil skattefritt) och
              bokför samlat mot 5800 / 2018
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2.5">
          {trips.length > 0 && (
            <button
              onClick={handleExportCsv}
              className="flex items-center gap-1.5 px-3.5 py-2 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-xl text-xs font-medium text-zinc-200"
            >
              <Download size={14} /> Exportera CSV
            </button>
          )}
          {unbookedTrips.length > 0 && activeFy && !activeFy.isClosed && (
            <button
              onClick={() => {
                if (
                  confirm(
                    `Bokföra ${unbookedTrips.length} obokförda resor (${formatSEK(unbookedTotal)}) mot 5800 Resor / 2018 Egen insättning?`,
                  )
                ) {
                  bookMutation.mutate();
                }
              }}
              disabled={bookMutation.isPending}
              className="flex items-center gap-2 px-4 py-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl text-xs font-semibold"
            >
              <Sparkles size={14} />
              Bokför obokförda ({unbookedTrips.length} st · {formatSEK(unbookedTotal)})
            </button>
          )}
        </div>
      </div>

      {/* KPIs */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">Total sträcka</div>
          <div className="text-2xl font-bold font-mono text-white mt-1">
            {(totalKm / 10).toFixed(1)} mil{' '}
            <span className="text-sm text-zinc-500 font-normal">({totalKm.toFixed(0)} km)</span>
          </div>
        </div>
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">Total milersättning</div>
          <div className="text-2xl font-bold font-mono text-emerald-400 mt-1">
            {formatSEK(totalAmount)}
          </div>
        </div>
        <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5">
          <div className="text-xs uppercase font-semibold text-zinc-500">Obokfört belopp</div>
          <div className="text-2xl font-bold font-mono text-amber-400 mt-1">
            {formatSEK(unbookedTotal)}
          </div>
        </div>
      </div>

      {notice && (
        <div className="bg-emerald-500/10 border border-emerald-500/20 text-emerald-300 rounded-xl px-4 py-3 text-xs flex items-center gap-2">
          <CheckCircle2 size={15} /> {notice}
        </div>
      )}

      {/* Quick Add Trip Form */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          createMutation.mutate();
        }}
        className="bg-zinc-900 border border-zinc-800 rounded-2xl p-5 space-y-3"
      >
        <div className="text-xs font-semibold uppercase text-zinc-400">Lägg till resa</div>
        <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
          <input
            type="date"
            required
            value={tripDate}
            onChange={(e) => setTripDate(e.target.value)}
            className="md:col-span-2 px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-xs text-white [color-scheme:dark]"
          />
          <input
            type="text"
            required
            value={fromLocation}
            onChange={(e) => setFromLocation(e.target.value)}
            placeholder="Från (t.ex. Kontoret)"
            className="md:col-span-2 px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500"
          />
          <input
            type="text"
            required
            value={toLocation}
            onChange={(e) => setToLocation(e.target.value)}
            placeholder="Till (t.ex. Kund X)"
            className="md:col-span-2 px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500"
          />
          <input
            type="text"
            required
            value={purpose}
            onChange={(e) => setPurpose(e.target.value)}
            placeholder="Ändamål (t.ex. Kundbesök, Inköp)"
            className="md:col-span-2 px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500"
          />
          <input
            type="number"
            step="0.1"
            min="0.1"
            required
            value={distanceKm}
            onChange={(e) => setDistanceKm(e.target.value)}
            placeholder="Km (totalt t&r)"
            className="md:col-span-1 px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
          />
          <input
            type="number"
            step="0.5"
            min="1"
            value={ratePerMil}
            onChange={(e) => setRatePerMil(e.target.value)}
            title="Kr per mil (Skatteverket: 25 kr/mil)"
            className="md:col-span-1 px-3 py-2 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white"
          />
          <button
            type="submit"
            disabled={createMutation.isPending}
            className="md:col-span-2 flex items-center justify-center gap-1.5 px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold"
          >
            <Plus size={15} /> Lägg till
          </button>
        </div>
      </form>

      {/* Trips Table */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl overflow-hidden">
        {isLoading ? (
          <div className="p-10 text-center text-zinc-500 text-sm">Laddar resor...</div>
        ) : trips.length === 0 ? (
          <div className="p-12 text-center text-zinc-500 text-sm">
            Inga resor registrerade ännu.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="bg-zinc-800/40 border-b border-zinc-800 text-[11px] uppercase text-zinc-400">
                <tr>
                  <th className="px-5 py-3 w-28">Datum</th>
                  <th className="px-4 py-3">Sträcka</th>
                  <th className="px-4 py-3">Ändamål</th>
                  <th className="px-4 py-3 text-right w-24">Km</th>
                  <th className="px-4 py-3 text-right w-32">Ersättning</th>
                  <th className="px-4 py-3 w-28">Status</th>
                  <th className="px-5 py-3 w-12" />
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-800/60">
                {trips.map((t) => (
                  <tr key={t.id} className="hover:bg-zinc-800/30">
                    <td className="px-5 py-3 font-mono text-xs text-zinc-400">{t.tripDate}</td>
                    <td className="px-4 py-3 text-zinc-200">
                      {t.fromLocation} → {t.toLocation}
                    </td>
                    <td className="px-4 py-3 text-zinc-400 text-xs">{t.purpose}</td>
                    <td className="px-4 py-3 text-right font-mono text-zinc-300">
                      {t.distanceKm} km
                    </td>
                    <td className="px-4 py-3 text-right font-mono font-medium text-white">
                      {formatSEK(t.amount)}
                    </td>
                    <td className="px-4 py-3">
                      {t.verifierId ? (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] bg-emerald-500/15 text-emerald-400">
                          <CheckCircle2 size={11} /> Bokförd
                        </span>
                      ) : (
                        <span className="text-xs text-amber-400">Obokförd</span>
                      )}
                    </td>
                    <td className="px-5 py-3 text-right">
                      {!t.verifierId && (
                        <button
                          onClick={() => deleteMutation.mutate(t.id)}
                          className="text-zinc-500 hover:text-red-400 p-1"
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
    </div>
  );
}
