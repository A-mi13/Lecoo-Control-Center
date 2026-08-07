import { useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useSettingsStore } from '@/stores/settings';
import { useTelemetryStore } from '@/stores/telemetry';

/**
 * Pushes persisted preferences into the parts of the app that don't read the
 * store themselves: the Rust poller, the logger, and the telemetry history
 * buffer.
 *
 * This has to run app-wide. It used to live in the Settings page, so a user who
 * picked a 10 s poll interval and restarted got the 3 s default until they
 * happened to open Settings again.
 */
export function useStartupSync() {
  const pollIntervalSec = useSettingsStore((s) => s.pollIntervalSec);
  const historyWindowMin = useSettingsStore((s) => s.historyWindowMin);
  const verboseLogging = useSettingsStore((s) => s.verboseLogging);
  const closeToTray = useSettingsStore((s) => s.closeToTray);
  const setMaxHistory = useTelemetryStore((s) => s.setMaxHistory);

  // Keep these in sync on change too, not just at startup — the Settings page
  // only writes to the store, so this is what makes a change take effect.
  useEffect(() => {
    invoke('set_poll_interval', { seconds: pollIntervalSec }).catch((e) =>
      console.error('set_poll_interval failed', e),
    );
  }, [pollIntervalSec]);

  useEffect(() => {
    // Samples arrive at roughly 1 Hz, so minutes × 60 is the sample budget.
    setMaxHistory(historyWindowMin * 60);
  }, [historyWindowMin, setMaxHistory]);

  useEffect(() => {
    invoke('set_log_level', { level: verboseLogging ? 'debug' : 'info' }).catch((e) =>
      console.error('set_log_level failed', e),
    );
  }, [verboseLogging]);

  useEffect(() => {
    invoke('set_close_to_tray', { enabled: closeToTray }).catch((e) =>
      console.error('set_close_to_tray failed', e),
    );
  }, [closeToTray]);
}
