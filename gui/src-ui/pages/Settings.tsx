import { useEffect, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { open as openExternal } from '@tauri-apps/plugin-shell';
import { Button } from '@/components/Button';
import { Card } from '@/components/Card';
import { ErrorLine, Page } from '@/components/Page';
import { Segment } from '@/components/Segment';
import { ThemeToggle } from '@/components/ThemeToggle';
import { Toggle } from '@/components/Toggle';
import { useAppVersion } from '@/hooks/useAppVersion';
import { useConnectionStatus, type ConnectionStatus } from '@/hooks/useConnectionStatus';
import { useDaemonSettings } from '@/hooks/useDaemonSettings';
import { useCapabilitiesStore } from '@/stores/capabilities';
import {
  useSettingsStore,
  type Language,
  type PollInterval,
  type TempUnit,
} from '@/stores/settings';
import { useUpdatesStore } from '@/stores/updates';

const LANGS: { value: Language; label: string }[] = [
  { value: 'en', label: 'English' },
  { value: 'ru', label: 'Русский' },
  { value: 'zh', label: '中文' },
];
const POLL_SECONDS: PollInterval[] = [3, 5, 10];
const REPO_URL = 'https://github.com/A-mi13/Lecoo-Control-Center';

export default function Settings() {
  const { t, i18n } = useTranslation();
  const guiVersion = useAppVersion();
  const status = useConnectionStatus();
  const board = useCapabilitiesStore((s) => s.caps?.board);

  // Subscribe to each setting individually so unrelated changes don't
  // rerender the whole page.
  const language = useSettingsStore((s) => s.language);
  const tempUnit = useSettingsStore((s) => s.tempUnit);
  const launchAtStartup = useSettingsStore((s) => s.launchAtStartup);
  const startMinimized = useSettingsStore((s) => s.startMinimized);
  const closeToTray = useSettingsStore((s) => s.closeToTray);
  const showTrayIcon = useSettingsStore((s) => s.showTrayIcon);
  const pollIntervalSec = useSettingsStore((s) => s.pollIntervalSec);
  const autoCheckUpdates = useSettingsStore((s) => s.autoCheckUpdates);
  const verboseLogging = useSettingsStore((s) => s.verboseLogging);
  // Writing to the store is all it takes: useStartupSync() follows it app-wide.
  const setSetting = useSettingsStore((s) => s.set);

  const { settings: daemon, refresh: refreshDaemon } = useDaemonSettings();
  const [statsBusy, setStatsBusy] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  // Sync settings.launchAtStartup with the real OS state on mount.
  useEffect(() => {
    invoke<boolean>('get_autostart')
      .then((enabled) => {
        if (enabled !== useSettingsStore.getState().launchAtStartup) {
          useSettingsStore.getState().set('launchAtStartup', enabled);
        }
      })
      .catch(() => {});
  }, []);

  // Sync settings.language with whatever i18next actually resolved to.
  // Without this the UI can render Russian (because the browser detector
  // picked it) while the control still shows English from the
  // default-initialised store.
  useEffect(() => {
    const resolved = LANGS.find((l) => l.value === i18n.resolvedLanguage)?.value;
    if (resolved && resolved !== language) setSetting('language', resolved);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [i18n.resolvedLanguage]);

  function flashToast(msg: string) {
    setToast(msg);
    setTimeout(() => setToast(null), 2500);
  }

  async function applyLanguage(lang: Language) {
    setSetting('language', lang);
    await i18n.changeLanguage(lang);
  }

  async function applyAutostart(enable: boolean) {
    setSetting('launchAtStartup', enable);
    try {
      await invoke('set_autostart', { enable });
    } catch (e) {
      setSetting('launchAtStartup', !enable);
      flashToast(String(e));
    }
  }

  async function applyUsageStats(enabled: boolean) {
    setStatsBusy(true);
    try {
      await invoke('set_usage_stats', { enabled });
    } catch (e) {
      flashToast(String(e));
    } finally {
      setStatsBusy(false);
      refreshDaemon();
    }
  }

  async function copyDiagnostics() {
    try {
      await navigator.clipboard.writeText(await invoke<string>('get_diagnostics_bundle'));
      flashToast(t('settings.support.copied'));
    } catch (e) {
      console.error('copy diagnostics failed', e);
      flashToast(t('settings.support.copy_failed'));
    }
  }

  return (
    <Page title={t('nav.settings')}>
      <Card title={t('settings.appearance')}>
        <Row label={t('settings.field.theme')}>
          <ThemeToggle />
        </Row>
        <Row label={t('settings.field.language')}>
          <Segment
            label={t('settings.field.language')}
            options={LANGS}
            value={language}
            onChange={applyLanguage}
          />
        </Row>
        <Row label={t('settings.field.temp_unit')}>
          <Segment<TempUnit>
            label={t('settings.field.temp_unit')}
            options={[
              { value: 'celsius', label: '°C' },
              { value: 'fahrenheit', label: '°F' },
            ]}
            value={tempUnit}
            onChange={(u) => setSetting('tempUnit', u)}
          />
        </Row>
      </Card>

      <Card title={t('settings.behavior')}>
        <ToggleRow
          label={t('settings.field.launch_at_startup')}
          checked={launchAtStartup}
          onChange={applyAutostart}
        />
        <ToggleRow
          label={t('settings.field.start_minimized')}
          checked={startMinimized}
          onChange={(v) => setSetting('startMinimized', v)}
        />
        <ToggleRow
          label={t('settings.field.close_to_tray')}
          // Without a tray icon there'd be no way to get the window back,
          // so closing always quits then (see ShellPrefs in Rust).
          hint={showTrayIcon ? undefined : t('settings.close_needs_tray')}
          checked={closeToTray && showTrayIcon}
          onChange={(v) => setSetting('closeToTray', v)}
          disabled={!showTrayIcon}
        />
        <ToggleRow
          label={t('settings.field.show_tray_icon')}
          checked={showTrayIcon}
          onChange={(v) => setSetting('showTrayIcon', v)}
        />
      </Card>

      <Card title={t('settings.sensors')}>
        <Row label={t('settings.field.poll_interval')}>
          <Segment
            label={t('settings.field.poll_interval')}
            options={POLL_SECONDS.map((s) => ({ value: s, label: t('settings.seconds', { s }) }))}
            value={pollIntervalSec}
            onChange={(v) => setSetting('pollIntervalSec', v)}
          />
        </Row>
      </Card>

      <Card title={t('settings.updates_group')}>
        <ToggleRow
          label={t('settings.field.auto_check_updates')}
          checked={autoCheckUpdates}
          onChange={(v) => setSetting('autoCheckUpdates', v)}
        />
        <UpdateChecker />
      </Card>

      <Card title={t('settings.privacy')}>
        <ToggleRow
          label={t('settings.field.usage_stats')}
          hint={t('settings.usage_stats_hint')}
          checked={daemon?.telemetryEnabled ?? false}
          onChange={applyUsageStats}
          disabled={!daemon || statsBusy}
        />
      </Card>

      <Card>
        <details>
          <summary className="text-sm font-semibold text-strong w-fit rounded">
            {t('settings.support.title')}
          </summary>
          <div className="mt-3">
            <ToggleRow
              label={t('settings.field.verbose_logging')}
              hint={t('settings.support.verbose_hint')}
              checked={verboseLogging}
              onChange={(v) => setSetting('verboseLogging', v)}
            />
            <dl className="text-sm mt-1">
              {[
                [t('settings.support.app'), guiVersion],
                [t('settings.support.service'), serviceLabel(status, t)],
                [t('settings.support.board'), board ?? '—'],
              ].map(([label, value]) => (
                <div key={label} className="flex justify-between gap-4 py-1.5">
                  <dt className="text-text">{label}</dt>
                  <dd className="font-semibold text-strong">{value}</dd>
                </div>
              ))}
            </dl>
            <div className="flex gap-2 mt-3">
              <Button onClick={copyDiagnostics}>{t('settings.support.copy')}</Button>
              <Button
                onClick={() => invoke('open_logs_dir').catch((e) => flashToast(String(e)))}
              >
                {t('settings.support.open_logs')}
              </Button>
            </div>
          </div>
        </details>
      </Card>

      <Card title={t('settings.about_group')}>
        <p className="text-sm text-text">{t('settings.about.tagline')}</p>
        <p className="text-sm text-mute mt-1">
          {t('settings.about.version', { v: guiVersion })}{' '}
          <button
            type="button"
            onClick={() => openExternal(REPO_URL).catch((e) => console.error(e))}
            className="text-accent-text underline-offset-2 hover:underline rounded"
          >
            {t('settings.about.github')}
          </button>
        </p>
      </Card>

      <div
        role="status"
        className={
          toast
            ? 'fixed bottom-6 right-6 bg-card border border-ctl rounded-lg px-4 py-3 text-sm text-strong shadow-lg z-50'
            : 'sr-only'
        }
      >
        {toast}
      </div>
    </Page>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-6 min-h-10 py-1">
      <span>
        <span className="block text-sm text-text">{label}</span>
        {hint ? <span className="block text-xs text-mute mt-0.5 max-w-[80ch]">{hint}</span> : null}
      </span>
      {children}
    </div>
  );
}

function ToggleRow({
  label,
  hint,
  checked,
  onChange,
  disabled,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <Row label={label} hint={hint}>
      <Toggle label={label} checked={checked} onChange={onChange} disabled={disabled} />
    </Row>
  );
}

function serviceLabel(status: ConnectionStatus, t: (k: string) => string): string {
  if (status.kind === 'connected') return status.daemonVersion || t('connection.connected');
  return t(`connection.${status.kind}`);
}

function UpdateChecker() {
  const { t } = useTranslation();
  const { result, busy, error, check } = useUpdatesStore();

  return (
    <div className="mt-2">
      <div className="flex items-center gap-4">
        <Button onClick={check} disabled={busy}>
          {busy ? t('settings.updates.checking') : t('settings.updates.check_button')}
        </Button>
        {result ? (
          <span className="text-sm text-text">
            {result.updateAvailable
              ? t('settings.updates.new_available', { v: result.latestVersion })
              : t('settings.updates.up_to_date')}
          </span>
        ) : null}
        {result?.updateAvailable ? (
          <Button
            primary
            onClick={() => openExternal(result.releaseUrl).catch((e) => console.error(e))}
          >
            {t('settings.updates.open_release')}
          </Button>
        ) : null}
      </div>
      <ErrorLine>{error}</ErrorLine>
    </div>
  );
}
