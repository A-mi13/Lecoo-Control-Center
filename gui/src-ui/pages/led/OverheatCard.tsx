import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { Slider } from '@/components/Slider';
import { Toggle } from '@/components/Toggle';
import { useAdoptSettings, type DaemonSettings } from '@/hooks/useDaemonSettings';
import { useTemperature } from '@/hooks/useTemperature';
import { PRESETS } from './presets';

/** Same as OVERHEAT_DEFAULT_C in lecoo-types. */
const DEFAULT_C = 95;
const MIN_C = 70;
const MAX_C = 100;
const TEST_FLASH_MS = 3000;

interface Props {
  settings: DaemonSettings | null;
  refresh: () => void;
}

export function OverheatCard({ settings, refresh }: Props) {
  const { t } = useTranslation();
  const temp = useTemperature();
  const [enabled, setEnabled] = useState(false);
  const [threshold, setThreshold] = useState(DEFAULT_C);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useAdoptSettings(settings, busy, (s) => {
    setEnabled(s.overheatAlertC != null);
    if (s.overheatAlertC != null) setThreshold(s.overheatAlertC);
  });

  async function run(command: string, args: Record<string, unknown>) {
    setBusy(true);
    setErr(null);
    try {
      await invoke(command, args);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
      refresh();
    }
  }

  function toggle(on: boolean) {
    setEnabled(on);
    void run('set_overheat_alert', { threshold: on ? threshold : null });
  }

  return (
    <Card
      title={t('led.overheat.title')}
      action={
        <Toggle
          checked={enabled}
          onChange={toggle}
          disabled={!settings || busy}
          label={t('led.overheat.title')}
        />
      }
    >
      <p className="text-sm text-text">
        {t('led.overheat.body', { temp: `${temp.convert(threshold)}${temp.label}` })}
      </p>
      <div className="mt-3 flex items-center gap-4">
        <div className="flex-1">
          <Slider
            min={MIN_C}
            max={MAX_C}
            value={threshold}
            onChange={setThreshold}
            onCommit={(v) => {
              if (enabled) void run('set_overheat_alert', { threshold: v });
            }}
            unit="°C"
            disabled={!enabled || busy}
          />
        </div>
        <button
          type="button"
          onClick={() => run('flash_led', { config: PRESETS.panic, durationMs: TEST_FLASH_MS })}
          disabled={busy}
          className="px-3 py-1.5 text-[11px] font-mono uppercase tracking-wide rounded-md border border-border text-text hover:border-accent hover:text-accent transition disabled:opacity-50"
        >
          {t('led.overheat.test')}
        </button>
      </div>
      {err ? <p className="text-xs text-warn font-mono mt-2">{err}</p> : null}
    </Card>
  );
}
