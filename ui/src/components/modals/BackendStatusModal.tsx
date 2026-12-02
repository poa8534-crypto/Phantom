import { X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, type Doctor } from '../../api';
import { hostFirewallLabel } from '../../security/hostfw';

export function BackendStatusModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [doctor, setDoctor] = useState<Doctor | null>(null);
  const [error, setError] = useState('');

  const refresh = () => {
    api.doctor().then(setDoctor).catch((e) => setError(String(e)));
  };
  useEffect(() => {
    if (open) refresh();
  }, [open]);
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [open, onClose]);
  if (!open) return null;

  return (
    <div data-covers className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
      <div className="w-full max-w-md rounded-2xl smoked-glass-heavy border border-slate-200 dark:border-white/10 p-5 space-y-3 text-xs text-slate-700 dark:text-slate-200">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">Status</h3>
          <button type="button" onClick={onClose} aria-label="Close">
            <X className="w-4 h-4" />
          </button>
        </div>
        {error && <p className="text-red-500">{error}</p>}
        {!doctor && !error && <p>Checking...</p>}
        {doctor && (
          <>
            <div className="space-y-1 font-mono">
              {doctor.models.map((m) => (
                <div key={m.name} className="flex justify-between">
                  <span>{m.name}</span>
                  <span>{m.loaded ? 'loaded' : m.ready ? 'ready' : 'not installed'}</span>
                </div>
              ))}
            </div>
            <div className="space-y-1 border-t border-slate-200 dark:border-white/10 pt-2">
              {doctor.kits.map((k) => (
                <div key={k.category} className="flex justify-between gap-3">
                  <span className="font-mono">{k.category}</span>
                  <span className="text-right">
                    {k.ready}/{k.total}
                    {k.missing.length > 0 && ` · missing ${k.missing.join(', ')}`}
                  </span>
                </div>
              ))}
            </div>
            {doctor.hostFirewall && (
              <div className="flex justify-between gap-3 border-t border-slate-200 dark:border-white/10 pt-2" title={doctor.hostFirewall.detail}>
                <span>Host firewall</span>
                <span>{hostFirewallLabel(doctor.hostFirewall)}</span>
              </div>
            )}
            <button
              type="button"
              onClick={() => api.unloadModel().then(refresh)}
              className="h-8 px-3 rounded-lg border border-emerald-500/40 font-medium"
            >
              Unload local model (frees video memory)
            </button>
          </>
        )}
      </div>
    </div>
  );
}
