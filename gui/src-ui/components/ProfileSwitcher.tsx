import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';

export type PowerProfile = 'Silent' | 'Default' | 'Performance';

const PROFILES: PowerProfile[] = ['Silent', 'Default', 'Performance'];

interface Props {
  /** null until the daemon's real profile is known — nothing is highlighted. */
  current: PowerProfile | null;
  onChange: (p: PowerProfile) => void;
  /** Profiles the board accepts. Defaults to all three when unknown. */
  available?: PowerProfile[];
}

export function ProfileSwitcher({ current, onChange, available }: Props) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);

  const shown = available && available.length > 0 ? available : PROFILES;

  async function apply(p: PowerProfile) {
    if (busy || p === current) return;
    setBusy(true);
    try {
      await invoke('set_power_profile', { profile: p });
      onChange(p);
    } catch (e) {
      console.error('set_power_profile failed', e);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="inline-flex gap-0.5 bg-bg-elev border border-border p-0.5 rounded-lg">
      {shown.map((p) => {
        const active = current === p;
        const key = `overview.profile.${p.toLowerCase()}`;
        return (
          <button
            key={p}
            type="button"
            // Only blocked while an apply is in flight. A not-yet-known
            // `current` must not disable the control: if the first
            // get_settings lands before the daemon is reachable there is
            // nothing to retry it, and the switcher would stay dead.
            onClick={() => apply(p)}
            disabled={busy}
            className={
              'px-3.5 py-1.5 text-[11px] font-medium rounded-md font-mono tracking-wide uppercase transition ' +
              (active
                ? 'bg-accent text-white shadow-md'
                : 'text-mute hover:text-text disabled:opacity-50')
            }
          >
            {t(key, p)}
          </button>
        );
      })}
    </div>
  );
}
