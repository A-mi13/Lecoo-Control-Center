import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { BreathConfig } from '@/pages/led/presets';

export interface DaemonSettings {
  powerProfile: string;
  /** Profiles to switch to with the power source, null leaves the current one. */
  profileOnAc: string | null;
  profileOnBattery: string | null;
  fanModeCpu: string;
  fanModeGpu: string;
  fanDutyCpu: number | null;
  fanDutyGpu: number | null;
  keyboardBacklight: string;
  keyboardCustom: number | null;
  ledMode: string;
  ledStatic: number | null;
  ledConfig: BreathConfig | null;
  /** What the ring shows while the laptop sleeps, same three fields. */
  ledSleepMode: string;
  ledSleepStatic: number | null;
  ledSleepConfig: BreathConfig | null;
  /** CPU °C that turns on the LED alarm, null when it's off. */
  overheatAlertC: number | null;
  /** The daemon's anonymous usage statistics. */
  telemetryEnabled: boolean;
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
    // The tray menu changes the profile and fan mode behind the page's back.
    const unlisten = [
      listen('connection-status', () => refresh()),
      listen('settings-changed', () => refresh()),
    ];
    return () => {
      cancelled = true;
      if (timer) clearTimeout(timer);
      unlisten.forEach((p) => p.then((fn) => fn()).catch(() => {}));
    };
  }, [refresh]);

  return { settings, refresh };
}

/**
 * Calls `adopt` once for every *new* settings snapshot.
 *
 * An effect that also depends on `busy` re-runs when an apply finishes. Without
 * the identity check it would adopt the snapshot fetched before that apply and
 * snap the control back to the old value. A snapshot landing mid-apply is
 * skipped as well, it may predate the change: the refresh() issued after the
 * apply brings the authoritative state.
 */
export function useAdoptSettings(
  settings: DaemonSettings | null,
  busy: boolean,
  adopt: (s: DaemonSettings) => void,
) {
  const seen = useRef<DaemonSettings | null>(null);
  const latest = useRef(adopt);
  useEffect(() => {
    latest.current = adopt;
  });

  useEffect(() => {
    if (!settings || settings === seen.current) return;
    seen.current = settings;
    if (!busy) latest.current(settings);
  }, [settings, busy]);
}
