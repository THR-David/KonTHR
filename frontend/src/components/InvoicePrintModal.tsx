import { useQuery } from '@tanstack/react-query';
import { getSettings } from '../api/client';
import type { Invoice } from '../types/models';
import { formatSEK } from '../utils/templates';
import { Printer, X } from 'lucide-react';

interface InvoicePrintModalProps {
  invoice: Invoice | null;
  onClose: () => void;
}

export default function InvoicePrintModal({ invoice, onClose }: InvoicePrintModalProps) {
  const { data: settings } = useQuery({
    queryKey: ['settings'],
    queryFn: getSettings,
  });

  if (!invoice) return null;

  // Group VAT breakdown by rate (25%, 12%, 6%, 0%)
  const vatGroups = new Map<number, { base: number; vat: number }>();
  for (const line of invoice.lines) {
    const existing = vatGroups.get(line.vatRate) || { base: 0, vat: 0 };
    existing.base += line.lineNet;
    existing.vat += line.lineVat;
    vatGroups.set(line.vatRate, existing);
  }
  const sortedVatRates = Array.from(vatGroups.entries()).sort((a, b) => b[0] - a[0]);

  const handlePrint = () => {
    window.print();
  };

  return (
    <div className="fixed inset-0 z-50 bg-zinc-950/85 backdrop-blur-sm overflow-y-auto p-4 md:p-8 invoice-print-backdrop">
      {/* Toolbar (hidden when printing) */}
      <div className="max-w-4xl mx-auto mb-4 flex items-center justify-between no-print">
        <div className="text-sm text-zinc-300 font-medium">
          Faktura #{invoice.invoiceNumber} — Förhandsgranskning (A4)
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={handlePrint}
            className="flex items-center gap-2 px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold"
          >
            <Printer size={16} />
            Skriv ut / Spara som PDF
          </button>
          <button
            onClick={onClose}
            className="p-2 bg-zinc-800 hover:bg-zinc-700 text-zinc-300 hover:text-white rounded-xl"
          >
            <X size={18} />
          </button>
        </div>
      </div>

      {/* Crisp White A4 Swedish Invoice Sheet */}
      <div className="max-w-4xl mx-auto bg-white text-gray-900 rounded-2xl shadow-2xl p-8 md:p-12 invoice-print-sheet">
        {/* Top Row */}
        <div className="flex justify-between items-start gap-8 pb-8 border-b border-gray-200">
          <div>
            <h1 className="text-2xl font-bold text-gray-900">
              {settings?.companyName || 'Min Enskilda Firma'}
            </h1>
            <div className="text-sm text-gray-600 mt-1 space-y-0.5">
              {settings?.address && <div>{settings.address}</div>}
              {(settings?.postalCode || settings?.city) && (
                <div>
                  {settings.postalCode} {settings.city}
                </div>
              )}
              {settings?.email && <div>{settings.email}</div>}
              {settings?.phone && <div>{settings.phone}</div>}
            </div>
          </div>

          <div className="text-right">
            <div className="text-3xl font-extrabold tracking-tight text-gray-900">FAKTURA</div>
            <table className="mt-3 ml-auto text-sm">
              <tbody>
                <tr>
                  <td className="pr-4 py-0.5 text-gray-500">Fakturanummer:</td>
                  <td className="py-0.5 font-mono font-bold text-gray-900">
                    {invoice.invoiceNumber}
                  </td>
                </tr>
                <tr>
                  <td className="pr-4 py-0.5 text-gray-500">Fakturadatum:</td>
                  <td className="py-0.5 font-mono text-gray-900">{invoice.issueDate}</td>
                </tr>
                <tr>
                  <td className="pr-4 py-0.5 text-gray-500">Förfallodatum:</td>
                  <td className="py-0.5 font-mono font-semibold text-gray-900">
                    {invoice.dueDate}
                  </td>
                </tr>
                {invoice.ourReference && (
                  <tr>
                    <td className="pr-4 py-0.5 text-gray-500">Vår referens:</td>
                    <td className="py-0.5 text-gray-900">{invoice.ourReference}</td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>

        {/* Customer Box */}
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-6 py-8">
          <div>
            <div className="text-xs font-semibold uppercase tracking-wider text-gray-400 mb-1.5">
              Faktureras till
            </div>
            <div className="text-base font-bold text-gray-900">{invoice.customer.name}</div>
            <div className="text-sm text-gray-700 mt-1 space-y-0.5">
              {invoice.customer.address && <div>{invoice.customer.address}</div>}
              {(invoice.customer.postalCode || invoice.customer.city) && (
                <div>
                  {invoice.customer.postalCode} {invoice.customer.city}
                </div>
              )}
              {invoice.customer.country && invoice.customer.country !== 'Sverige' && (
                <div>{invoice.customer.country}</div>
              )}
              {invoice.customer.orgNumber && (
                <div className="text-xs text-gray-500 mt-1">
                  Org.nr: {invoice.customer.orgNumber}
                </div>
              )}
            </div>
          </div>

          <div className="sm:text-right text-sm text-gray-700 space-y-1">
            {invoice.yourReference && (
              <div>
                <span className="text-gray-500">Er referens: </span>
                <span className="font-medium text-gray-900">{invoice.yourReference}</span>
              </div>
            )}
            <div>
              <span className="text-gray-500">Dröjsmålsränta: </span>
              <span>8% + gällande referensränta</span>
            </div>
            <div>
              <span className="text-gray-500">Valuta: </span>
              <span>{invoice.currency}</span>
            </div>
          </div>
        </div>

        {/* Line Items Table */}
        <table className="w-full text-sm border-collapse mt-2">
          <thead>
            <tr className="border-y-2 border-gray-900 text-xs uppercase tracking-wider text-gray-600">
              <th className="py-2.5 text-left">Beskrivning</th>
              <th className="py-2.5 text-right w-20">Antal</th>
              <th className="py-2.5 text-left pl-2 w-16">Enhet</th>
              <th className="py-2.5 text-right w-28">Á-pris</th>
              <th className="py-2.5 text-right w-16">Moms</th>
              <th className="py-2.5 text-right w-32">Belopp exkl. moms</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-gray-200">
            {invoice.lines.map((line) => (
              <tr key={line.id}>
                <td className="py-3 pr-3 text-gray-900">{line.description}</td>
                <td className="py-3 text-right font-mono text-gray-700">{line.quantity}</td>
                <td className="py-3 pl-2 text-gray-600">{line.unit}</td>
                <td className="py-3 text-right font-mono text-gray-700">
                  {formatSEK(line.unitPrice)}
                </td>
                <td className="py-3 text-right font-mono text-gray-600">{line.vatRate}%</td>
                <td className="py-3 text-right font-mono font-medium text-gray-900">
                  {formatSEK(line.lineNet)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>

        {/* Totals & VAT Breakdown */}
        <div className="mt-8 pt-6 border-t border-gray-200 grid grid-cols-1 sm:grid-cols-2 gap-8">
          <div>
            {invoice.notes && (
              <div className="text-sm text-gray-700 whitespace-pre-line mb-4">
                <div className="text-xs font-semibold uppercase text-gray-400 mb-1">Meddelande</div>
                {invoice.notes}
              </div>
            )}

            {/* VAT spec required by Swedish Mervärdesskattelagen */}
            <div className="text-xs text-gray-600">
              <div className="font-semibold uppercase text-gray-400 mb-1.5">Momsspecifikation</div>
              <table className="w-full max-w-xs">
                <thead>
                  <tr className="text-gray-400 border-b border-gray-200">
                    <th className="py-1 text-left">Momssats</th>
                    <th className="py-1 text-right">Underlag</th>
                    <th className="py-1 text-right">Moms</th>
                  </tr>
                </thead>
                <tbody>
                  {sortedVatRates.map(([rate, g]) => (
                    <tr key={rate}>
                      <td className="py-1 font-mono">{rate}%</td>
                      <td className="py-1 text-right font-mono">{formatSEK(g.base)}</td>
                      <td className="py-1 text-right font-mono">{formatSEK(g.vat)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>

          <div className="space-y-2 text-sm">
            <div className="flex justify-between text-gray-600">
              <span>Summa exkl. moms</span>
              <span className="font-mono">{formatSEK(invoice.subtotal)}</span>
            </div>
            <div className="flex justify-between text-gray-600">
              <span>Moms totalt</span>
              <span className="font-mono">{formatSEK(invoice.vatTotal)}</span>
            </div>
            <div className="flex justify-between items-center pt-3 border-t-2 border-gray-900 text-lg font-extrabold text-gray-900">
              <span>Att betala</span>
              <span className="font-mono">{formatSEK(invoice.total)}</span>
            </div>
          </div>
        </div>

        {/* Swedish Payment & Legal Footer */}
        <div className="mt-12 pt-6 border-t border-gray-300 grid grid-cols-1 sm:grid-cols-3 gap-6 text-xs text-gray-600">
          <div className="space-y-1">
            <div className="font-bold text-gray-900 uppercase">Betalningsuppgifter</div>
            {settings?.bankgiro && (
              <div>
                Bankgiro: <strong className="font-mono text-gray-900">{settings.bankgiro}</strong>
              </div>
            )}
            {settings?.plusgiro && (
              <div>
                Plusgiro: <strong className="font-mono text-gray-900">{settings.plusgiro}</strong>
              </div>
            )}
            {settings?.bankAccount && (
              <div>
                Bankkonto: <strong className="font-mono text-gray-900">{settings.bankAccount}</strong>
              </div>
            )}
            {settings?.swish && (
              <div>
                Swish: <strong className="font-mono text-gray-900">{settings.swish}</strong>
              </div>
            )}
            <div>
              Ange referens:{' '}
              <strong className="font-mono text-gray-900">Faktura {invoice.invoiceNumber}</strong>
            </div>
          </div>

          <div className="space-y-1">
            <div className="font-bold text-gray-900 uppercase">Företagsuppgifter</div>
            {settings?.orgNumber && (
              <div>
                Org.nr: <span className="font-mono">{settings.orgNumber}</span>
              </div>
            )}
            {settings?.vatNumber && (
              <div>
                Momsreg.nr (VAT): <span className="font-mono">{settings.vatNumber}</span>
              </div>
            )}
            {settings?.fSkatt && (
              <div className="font-semibold text-gray-900">Godkänd för F-skatt</div>
            )}
          </div>

          <div className="space-y-1">
            <div className="font-bold text-gray-900 uppercase">Kontakt</div>
            <div>{settings?.companyName}</div>
            {settings?.email && <div>{settings.email}</div>}
            {settings?.phone && <div>{settings.phone}</div>}
          </div>
        </div>
      </div>
    </div>
  );
}
