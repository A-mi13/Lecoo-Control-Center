import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { Segment } from '@/components/Segment';
import { useAdoptSettings, type DaemonSettings } from '@/hooks/useDaemonSettings';
import { PRESETS, type BreathConfig, type PresetName } from './presets';

/** Calm ones only: nobody wants a strobe next to the bed. */
const SLEEP_PRESETS: PresetName[] = ['sleep', 'zen', 'sonar', 'smooth'];

type Choice = 'off' | 'auto' | PresetName;

function sameConfig(a: BreathConfig, b: BreathConfig): boolean {
  return (Object.keys(a) as (keyof BreathConfig)[]).every((k) => a[k] === b[k]);
}

/** null when the daemon holds something this card doesn't offer. */
export function sleepChoice(s: DaemonSettings): Choice | null {
  if (s.ledSleepMode === 'Auto') return 'auto';
  if (s.ledSleepMode === 'Static') return s.ledSleepStatic === 0 ? 'off' : null;
  const cfg = s.ledSleepConfig;
  if (!cfg) return null;
  return SLEEP_PRESETS.find((name) => sameConfig(PRESETS[name], cfg)) ?? null;
}

function toMode(choice: Choice) {
  if (choice === 'auto') return { kind: 'auto' };
  if (choice === 'off') return { kind: 'custom', value: 0 };
  return { kind: 'animation', config: PRESETS[choice] };
}

interface Props {
  settings: DaemonSettings | null;
  refresh: () => void;
  hasAnimation: boolean;
}

export function SleepCard({ settings, refresh, hasAnimation }: Props) {
  const { t } = useTranslation();
  const [choice, setChoice] = useState<Choice | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useAdoptSettings(settings, busy, (s) => setChoice(sleepChoice(s)));

  async function apply(next: Choice) {
    const prev = choice;
    setChoice(next);
    setBusy(true);
    setErr(null);
    try {
      await invoke('set_led_on_sleep', { mode: toMode(next) });
    } catch (e) {
      setErr(String(e));
      setChoice(prev);
    } finally {
      setBusy(false);
      refresh();
    }
  }

  const options: { value: Choice; label: string }[] = [
    { value: 'off', label: t('led.sleep.off') },
    { value: 'auto', label: t('led.mode.auto') },
    ...(hasAnimation
      ? SLEEP_PRESETS.map((name) => ({ value: name, label: t(`led.preset.${name}`) }))
      : []),
  ];

  return (
    <Card title={t('led.sleep.title')}>
      <p className="text-sm text-text mb-3">{t('led.sleep.body')}</p>
      <Segment options={options} value={choice} onChange={apply} disabled={busy} size="sm" />
      {err ? <p className="text-xs text-warn font-mono mt-2">{err}</p> : null}
    </Card>
  );
}
