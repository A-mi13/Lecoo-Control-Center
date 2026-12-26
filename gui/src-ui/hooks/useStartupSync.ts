import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { useSettingsStore } from '@/stores/settings';
import { useTelemetryStore } from '@/stores/telemetry';
import { useUpdatesStore } from '@/stores/updates';

/** Lets the window and the daemon connection come up first. */
const FIRST_UPDATE_CHECK_MS = 10_000;
/** The longest period the chart offers. */
const HISTORY_SECONDS = 30 * 60;
const UPDATE_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;

function push(command: string, args: Record<string, unknown>) {
  invoke(command, args).catch((e) => console.error(`${command} failed`, e));
}

/**
 * Pushes persisted preferences into the parts of the app that don't read the
 * store themselves: the Rust poller, the logger, the tray and the telemetry
 * history buffer.
 *
 * This has to run app-wide. It used to live in the Settings page, so a user who
 * picked a 10 s poll interval and restarted got the 3 s default until they
 * happened to open Settings again. The effects also follow changes: the
 * Settings page only writes to the store.
 */
export function useStartupSync() {
  const { t, i18n } = useTranslation();
  const pollIntervalSec = useSettingsStore((s) => s.pollIntervalSec);
  const verboseLogging = useSettingsStore((s) => s.verboseLogging);
  const startMinimized = useSettingsStore((s) => s.startMinimized);
  const closeToTray = useSettingsStore((s) => s.closeToTray);
  const showTrayIcon = useSettingsStore((s) => s.showTrayIcon);
  const autoCheckUpdates = useSettingsStore((s) => s.autoCheckUpdates);
  const setMaxHistory = useTelemetryStore((s) => s.setMaxHistory);
  const checkUpdates = useUpdatesStore((s) => s.check);

  useEffect(() => {
    push('set_poll_interval', { seconds: pollIntervalSec });
  }, [pollIntervalSec]);

  useEffect(() => {
    setMaxHistory(Math.ceil(HISTORY_SECONDS / pollIntervalSec));
  }, [pollIntervalSec, setMaxHistory]);

  useEffect(() => {
    push('set_log_level', { level: verboseLogging ? 'debug' : 'info' });
  }, [verboseLogging]);

  useEffect(() => {
    push('set_shell_prefs', { prefs: { startMinimized, closeToTray, showTrayIcon } });
  }, [startMinimized, closeToTray, showTrayIcon]);

  // The tray menu is native, it can't translate itself.
  useEffect(() => {
    // Screen readers pick their voice by it
    document.documentElement.lang = i18n.resolvedLanguage ?? 'en';
    push('set_tray_labels', {
      labels: {
        open: t('tray.open'),
        quit: t('tray.quit'),
        profile: t('power.title'),
        silent: t('power.profile.silent'),
        default: t('power.profile.default'),
        performance: t('power.profile.performance'),
        fans: t('fans.title'),
        fanAuto: t('fans.mode.auto'),
        fanFull: t('fans.mode.full'),
      },
    });
  }, [t, i18n.resolvedLanguage]);

  useEffect(() => {
    if (!autoCheckUpdates) return;
    const first = setTimeout(checkUpdates, FIRST_UPDATE_CHECK_MS);
    const repeat = setInterval(checkUpdates, UPDATE_CHECK_INTERVAL_MS);
    return () => {
      clearTimeout(first);
      clearInterval(repeat);
    };
  }, [autoCheckUpdates, checkUpdates]);
}
