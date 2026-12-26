import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { useAdoptSettings, useDaemonSettings } from './useDaemonSettings';

export type Profile = 'Silent' | 'Default' | 'Performance';

const ALL: Profile[] = ['Silent', 'Default', 'Performance'];

/** The power profile and how to change it, shared by the Overview and Power pages. */
export function usePowerProfile() {
  const caps = useCapabilitiesStore((s) => s.caps);
  const { settings, refresh } = useDaemonSettings();
  // null until the daemon's real profile is known, nothing is highlighted then
  const [current, setCurrent] = useState<Profile | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useAdoptSettings(settings, busy, (s) => {
    const p = ALL.find((x) => x === s.powerProfile);
    if (p) setCurrent(p);
  });

  async function apply(p: Profile) {
    if (busy || p === current) return;
    const prev = current;
    setCurrent(p);
    setBusy(true);
    setErr(null);
    try {
      await invoke('set_power_profile', { profile: p });
    } catch (e) {
      setErr(String(e));
      setCurrent(prev);
    } finally {
      setBusy(false);
      // Re-read the authoritative state either way: the daemon updates its
      // settings before replying, so this reflects the apply.
      refresh();
    }
  }

  // Only what this board accepts. An empty list means it has no such register.
  const profiles = caps ? ALL.filter((p) => caps.powerProfiles.includes(p)) : ALL;

  return { profiles, current, apply, busy, err, settings, refresh };
}
