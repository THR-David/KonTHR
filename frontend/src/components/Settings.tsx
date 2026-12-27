import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { getPaperlessStatus, getSettings, updateSettings } from '../api/client';
import {
  Building2,
  Receipt,
  CreditCard,
  Save,
  CheckCircle2,
  AlertCircle,
  RefreshCw,
} from 'lucide-react';

export default function Settings() {
  const queryClient = useQueryClient();

  const { data: settings } = useQuery({
    queryKey: ['settings'],
    queryFn: getSettings,
  });

  const {
    data: paperlessStatus,
    refetch: testPaperless,
    isFetching: testingPaperless,
  } = useQuery({
    queryKey: ['paperlessStatus'],
    queryFn: getPaperlessStatus,
    retry: false,
  });

  const [companyName, setCompanyName] = useState('');
  const [orgNumber, setOrgNumber] = useState('');
  const [vatNumber, setVatNumber] = useState('');
  const [fSkatt, setFSkatt] = useState(true);
  const [address, setAddress] = useState('');
  const [postalCode, setPostalCode] = useState('');
  const [city, setCity] = useState('');
  const [email, setEmail] = useState('');
  const [phone, setPhone] = useState('');
  const [vatReportingPeriod, setVatReportingPeriod] = useState<'monthly' | 'quarterly' | 'yearly'>('yearly');
  const [accountingMethod, setAccountingMethod] = useState<'kontantmetoden' | 'fakturametoden'>('kontantmetoden');

  const [bankgiro, setBankgiro] = useState('');
  const [plusgiro, setPlusgiro] = useState('');
  const [bankAccount, setBankAccount] = useState('');
  const [swish, setSwish] = useState('');
  const [nextInvoiceNumber, setNextInvoiceNumber] = useState(1001);
  const [defaultPaymentDays, setDefaultPaymentDays] = useState(30);

  const [paperlessUrl, setPaperlessUrl] = useState('');
  const [paperlessToken, setPaperlessToken] = useState('');
  const [paperlessInboxTag, setPaperlessInboxTag] = useState('');
  const [paperlessBookedTag, setPaperlessBookedTag] = useState('bokförd');
  const [savedNotice, setSavedNotice] = useState(false);

  useEffect(() => {
    if (settings) {
      setCompanyName(settings.companyName);
      setOrgNumber(settings.orgNumber);
      setVatNumber(settings.vatNumber || '');
      setFSkatt(settings.fSkatt ?? true);
      setAddress(settings.address);
      setPostalCode(settings.postalCode);
      setCity(settings.city);
      setEmail(settings.email || '');
      setPhone(settings.phone || '');
      setVatReportingPeriod(settings.vatReportingPeriod);
      setAccountingMethod(settings.accountingMethod);
      setBankgiro(settings.bankgiro || '');
      setPlusgiro(settings.plusgiro || '');
      setBankAccount(settings.bankAccount || '');
      setSwish(settings.swish || '');
      setNextInvoiceNumber(settings.nextInvoiceNumber || 1001);
      setDefaultPaymentDays(settings.defaultPaymentDays ?? 30);
      setPaperlessUrl(settings.paperlessUrl);
      setPaperlessInboxTag(settings.paperlessInboxTag);
      setPaperlessBookedTag(settings.paperlessBookedTag);
    }
  }, [settings]);

  const saveMutation = useMutation({
    mutationFn: () =>
      updateSettings({
        companyName,
        orgNumber,
        vatNumber,
        fSkatt,
        address,
        postalCode,
        city,
        email,
        phone,
        vatReportingPeriod,
        accountingMethod,
        bankgiro,
        plusgiro,
        bankAccount,
        swish,
        nextInvoiceNumber,
        defaultPaymentDays,
        paperlessUrl,
        paperlessToken: paperlessToken.trim() ? paperlessToken.trim() : undefined,
        paperlessInboxTag,
        paperlessBookedTag,
      }),
    onSuccess: () => {
      setPaperlessToken('');
      setSavedNotice(true);
      queryClient.invalidateQueries({ queryKey: ['settings'] });
      queryClient.invalidateQueries({ queryKey: ['paperlessStatus'] });
      queryClient.invalidateQueries({ queryKey: ['paperlessDocuments'] });
      setTimeout(() => setSavedNotice(false), 3000);
    },
  });

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        saveMutation.mutate();
      }}
      className="space-y-6 max-w-4xl"
    >
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-white">Inställningar</h1>
          <p className="text-xs text-zinc-400 mt-1">
            Företagsuppgifter (SIE4 & Faktura), betalningsuppgifter och Paperless-ngx
          </p>
        </div>
        <button
          type="submit"
          disabled={saveMutation.isPending}
          className="flex items-center gap-2 px-5 py-2.5 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold shadow-lg shadow-blue-600/20"
        >
          <Save size={16} />
          {saveMutation.isPending ? 'Sparar...' : 'Spara inställningar'}
        </button>
      </div>

      {savedNotice && (
        <div className="bg-emerald-500/10 border border-emerald-500/20 text-emerald-300 rounded-xl px-4 py-3 text-sm flex items-center gap-2">
          <CheckCircle2 size={16} /> Inställningarna sparades!
        </div>
      )}

      {/* Company Settings */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-4">
        <div className="flex items-center gap-2.5 text-base font-bold text-white border-b border-zinc-800 pb-3">
          <Building2 size={18} className="text-blue-400" />
          Företagsuppgifter (Enskild Firma)
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Företagsnamn / Firmanamn
            </label>
            <input
              type="text"
              value={companyName}
              onChange={(e) => setCompanyName(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Organisationsnummer / Personnummer
            </label>
            <input
              type="text"
              value={orgNumber}
              onChange={(e) => setOrgNumber(e.target.value)}
              placeholder="YYMMDD-XXXX"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Momsreg.nr (VAT-nummer)
            </label>
            <input
              type="text"
              value={vatNumber}
              onChange={(e) => setVatNumber(e.target.value)}
              placeholder="SE800101123401"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
            />
          </div>

          <div className="flex items-center pt-5">
            <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer">
              <input
                type="checkbox"
                checked={fSkatt}
                onChange={(e) => setFSkatt(e.target.checked)}
                className="w-4 h-4 rounded"
              />
              <span>Godkänd för F-skatt (visas på fakturor)</span>
            </label>
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Gatuadress
            </label>
            <input
              type="text"
              value={address}
              onChange={(e) => setAddress(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                Postnummer
              </label>
              <input
                type="text"
                value={postalCode}
                onChange={(e) => setPostalCode(e.target.value)}
                className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
              />
            </div>
            <div>
              <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
                Ort
              </label>
              <input
                type="text"
                value={city}
                onChange={(e) => setCity(e.target.value)}
                className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
              />
            </div>
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              E-post
            </label>
            <input
              type="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Telefon
            </label>
            <input
              type="text"
              value={phone}
              onChange={(e) => setPhone(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Redovisningsmetod
            </label>
            <select
              value={accountingMethod}
              onChange={(e) =>
                setAccountingMethod(e.target.value as 'kontantmetoden' | 'fakturametoden')
              }
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
            >
              <option value="kontantmetoden">Kontantmetoden (vanligast för enskild firma)</option>
              <option value="fakturametoden">Fakturametoden</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Momsperiod
            </label>
            <select
              value={vatReportingPeriod}
              onChange={(e) =>
                setVatReportingPeriod(e.target.value as 'monthly' | 'quarterly' | 'yearly')
              }
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white"
            >
              <option value="yearly">Helår (omsättning &lt; 1 MSEK)</option>
              <option value="quarterly">Kvartal</option>
              <option value="monthly">Månad</option>
            </select>
          </div>
        </div>
      </div>

      {/* Invoice & Payment Details */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-4">
        <div className="flex items-center gap-2.5 text-base font-bold text-white border-b border-zinc-800 pb-3">
          <CreditCard size={18} className="text-purple-400" />
          Faktura- & Betalningsuppgifter
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Bankgiro
            </label>
            <input
              type="text"
              value={bankgiro}
              onChange={(e) => setBankgiro(e.target.value)}
              placeholder="1234-5678"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Plusgiro
            </label>
            <input
              type="text"
              value={plusgiro}
              onChange={(e) => setPlusgiro(e.target.value)}
              placeholder="12 34 56-7"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Bankkonto / IBAN
            </label>
            <input
              type="text"
              value={bankAccount}
              onChange={(e) => setBankAccount(e.target.value)}
              placeholder="Clearing + kontonr eller IBAN"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Swish (Företagsswish)
            </label>
            <input
              type="text"
              value={swish}
              onChange={(e) => setSwish(e.target.value)}
              placeholder="123 456 78 90"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Nästa fakturanummer
            </label>
            <input
              type="number"
              min={1}
              value={nextInvoiceNumber}
              onChange={(e) => setNextInvoiceNumber(Number(e.target.value))}
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Standard betalningsvillkor (dagar)
            </label>
            <input
              type="number"
              min={0}
              value={defaultPaymentDays}
              onChange={(e) => setDefaultPaymentDays(Number(e.target.value))}
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white"
            />
          </div>
        </div>
      </div>

      {/* Paperless-ngx Integration */}
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl p-6 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800 pb-3">
          <div className="flex items-center gap-2.5 text-base font-bold text-white">
            <Receipt size={18} className="text-emerald-400" />
            Paperless-ngx Integration
          </div>

          <button
            type="button"
            onClick={() => testPaperless()}
            className="flex items-center gap-1.5 px-3 py-1.5 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-lg text-xs text-zinc-200"
          >
            <RefreshCw size={13} className={testingPaperless ? 'animate-spin' : ''} />
            Testa anslutning
          </button>
        </div>

        {paperlessStatus && (
          <div
            className={`rounded-xl p-3.5 text-xs flex items-center gap-2.5 border ${
              paperlessStatus.connected
                ? 'bg-emerald-500/10 border-emerald-500/20 text-emerald-300'
                : 'bg-zinc-800/60 border-zinc-700 text-zinc-300'
            }`}
          >
            {paperlessStatus.connected ? (
              <>
                <CheckCircle2 size={15} className="text-emerald-400 shrink-0" />
                <span>
                  Ansluten till <strong>{paperlessStatus.url}</strong> ({paperlessStatus.documentCount}{' '}
                  dokument, {paperlessStatus.tags.length} taggar)
                </span>
              </>
            ) : (
              <>
                <AlertCircle size={15} className="text-amber-400 shrink-0" />
                <span>{paperlessStatus.error || 'Ej ansluten'}</span>
              </>
            )}
          </div>
        )}

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Paperless-ngx URL
            </label>
            <input
              type="url"
              value={paperlessUrl}
              onChange={(e) => setPaperlessUrl(e.target.value)}
              placeholder="http://192.168.1.50:8000"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              API Auth Token
            </label>
            <input
              type="password"
              value={paperlessToken}
              onChange={(e) => setPaperlessToken(e.target.value)}
              placeholder={
                settings?.paperlessTokenConfigured
                  ? '•••••••••••• (sparad — lämna tom för att behålla)'
                  : 'Klistra in token från Paperless profilsida'
              }
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm font-mono text-white placeholder-zinc-500"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Inkorgs-tagg <span className="text-zinc-600 normal-case">(valfri)</span>
            </label>
            <input
              type="text"
              value={paperlessInboxTag}
              onChange={(e) => setPaperlessInboxTag(e.target.value)}
              placeholder="t.ex. bokföring (tom = alla)"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Tagg efter bokföring
            </label>
            <input
              type="text"
              value={paperlessBookedTag}
              onChange={(e) => setPaperlessBookedTag(e.target.value)}
              placeholder="bokförd"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-sm text-white placeholder-zinc-500"
            />
          </div>
        </div>
      </div>
    </form>
  );
}
