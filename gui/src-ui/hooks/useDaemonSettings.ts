import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface DaemonSettings {
  powerProfile: string;
  fanModeCpu: string;
  fanModeGpu: string;
  fanDutyCpu: number | null;
  fanDutyGpu: number | null;
  keyboardBacklight: string;
  keyboardCustom: number | null;
  ledMode: string;
  ledStatic: number | null;
  charge: string;
}

/**
 * The daemon's current settings, fetched on mount.
 *
 * Pages are unmounted when the user navigates away, so local state alone
 * resets a control to its hardcoded default even though the hardware is still
 * set to whatever was applied. Seeding from here keeps the UI honest.
 *
 * Returns `null` until the first successful fetch (and after a failure), which
 * callers should treat as "keep the current value" rather than "reset".
 */
export function useDaemonSettings(): {
  settings: DaemonSettings | null;
  refresh: () => void;
} {
  const [settings, setSettings] = useState<DaemonSettings | null>(null);

  const refresh = useCallback(() => {
    invoke<DaemonSettings>('get_settings')
      .then(setSettings)
      .catch(() => {
        // Daemon unreachable — leave the last known values in place.
      });
  }, []);

  useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;

    // The daemon may not be reachable on the first tick (service still coming
    // up, or the poller hasn't connected yet). Retry a few times so the state
    // doesn't stay unknown until the user happens to trigger a reconnect.
    let attempt = 0;
    const seed = () => {
      invoke<DaemonSettings>('get_settings')
        .then((s) => {
          if (!cancelled) setSettings(s);
        })
        .catch(() => {
          if (cancelled || attempt >= 5) return;
          attempt += 1;
          timer = setTimeout(seed, 1000);
        });
    };
    seed();

    // Re-read after a reconnect: the daemon may have restarted, or restored
    // state on resume, so what we cached could be stale.
    const unlisten = listen('connection-status', () => refresh());
    return () => {
      cancelled = true;
      if (timer) clearTimeout(timer);
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, [refresh]);

  return { settings, refresh };
}
