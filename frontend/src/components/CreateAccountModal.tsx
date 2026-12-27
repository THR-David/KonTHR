import { useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import { createAccount } from '../api/client';
import { X } from 'lucide-react';

interface CreateAccountModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSuccess: () => void;
}

export default function CreateAccountModal({
  isOpen,
  onClose,
  onSuccess,
}: CreateAccountModalProps) {
  const [accountNumber, setAccountNumber] = useState('');
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');

  const mutation = useMutation({
    mutationFn: () =>
      createAccount({
        accountNumber: Number(accountNumber),
        name,
        description: description.trim() || null,
      }),
    onSuccess: () => {
      setAccountNumber('');
      setName('');
      setDescription('');
      onSuccess();
    },
  });

  if (!isOpen) return null;

  const num = Number(accountNumber);
  const autoType =
    num >= 1000 && num <= 1999
      ? 'Tillgång'
      : num >= 2000 && num <= 2099
      ? 'Eget kapital'
      : num >= 2100 && num <= 2999
      ? 'Skuld'
      : (num >= 3000 && num <= 3999) || (num >= 8300 && num <= 8399)
      ? 'Intäkt'
      : num >= 4000 && num <= 8999
      ? 'Kostnad'
      : '—';

  return (
    <div className="fixed inset-0 bg-zinc-950/80 backdrop-blur-sm flex items-center justify-center z-50 p-4">
      <div className="bg-zinc-900 border border-zinc-800 rounded-2xl max-w-md w-full overflow-hidden shadow-2xl">
        <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
          <h2 className="text-lg font-bold text-white">Nytt BAS-konto</h2>
          <button onClick={onClose} className="text-zinc-400 hover:text-white p-1">
            <X size={18} />
          </button>
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            mutation.mutate();
          }}
          className="p-6 space-y-4"
        >
          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Kontonummer (1000–9999)
            </label>
            <input
              type="number"
              min={1000}
              max={9999}
              required
              value={accountNumber}
              onChange={(e) => setAccountNumber(e.target.value)}
              placeholder="t.ex. 6540"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-white font-mono text-sm"
            />
            <p className="text-xs text-zinc-500 mt-1">Kontotyp: {autoType}</p>
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Kontonamn
            </label>
            <input
              type="text"
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="t.ex. IT-tjänster"
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-white text-sm"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-zinc-400 uppercase mb-1.5">
              Beskrivning (valfri)
            </label>
            <input
              type="text"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-zinc-800 border border-zinc-700 rounded-xl text-white text-sm"
            />
          </div>

          {mutation.isError && (
            <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl p-3">
              {String(mutation.error)}
            </div>
          )}

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 bg-zinc-800 hover:bg-zinc-700 text-zinc-300 rounded-xl text-sm"
            >
              Avbryt
            </button>
            <button
              type="submit"
              disabled={mutation.isPending}
              className="px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-semibold"
            >
              {mutation.isPending ? 'Skapar...' : 'Skapa konto'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
