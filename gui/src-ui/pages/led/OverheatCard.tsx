import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Button } from '@/components/Button';
import { Card } from '@/components/Card';
import { ErrorLine } from '@/components/Page';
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

  return (
    <Card
      title={t('led.overheat.title')}
      action={
        <Toggle
          checked={enabled}
          onChange={(on) => {
            setEnabled(on);
            void run('set_overheat_alert', { threshold: on ? threshold : null });
          }}
          disabled={!settings}
          label={t('led.overheat.title')}
        />
      }
    >
      <div className="flex items-center gap-4">
        <div className="flex-1">
          <Slider
            label={t('led.overheat.threshold')}
            min={MIN_C}
            max={MAX_C}
            value={threshold}
            onChange={setThreshold}
            onCommit={(v) => {
              if (enabled) void run('set_overheat_alert', { threshold: v });
            }}
            text={`${temp.convert(threshold)} ${temp.label}`}
            disabled={!enabled}
          />
        </div>
        <Button
          onClick={() => run('flash_led', { config: PRESETS.panic, durationMs: TEST_FLASH_MS })}
          disabled={busy}
        >
          {t('led.overheat.test')}
        </Button>
      </div>
      <p className="text-sm text-mute mt-2">{t('led.overheat.body')}</p>
      <ErrorLine>{err}</ErrorLine>
    </Card>
  );
}
