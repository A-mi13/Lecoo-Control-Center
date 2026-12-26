import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { ErrorLine } from '@/components/Page';
import { useAdoptSettings, type DaemonSettings } from '@/hooks/useDaemonSettings';
import { PRESETS, presetOf, type PresetName } from './presets';

/** Calm ones only: nobody wants a strobe next to the bed. */
const SLEEP_PRESETS: PresetName[] = ['sleep', 'zen', 'sonar', 'smooth'];

type Choice = 'off' | 'auto' | PresetName;

/** null when the daemon holds something this card doesn't offer. */
export function sleepChoice(s: DaemonSettings): Choice | null {
  if (s.ledSleepMode === 'Auto') return 'auto';
  if (s.ledSleepMode === 'Static') return s.ledSleepStatic === 0 ? 'off' : null;
  const name = s.ledSleepConfig ? presetOf(s.ledSleepConfig) : null;
  return name && SLEEP_PRESETS.includes(name) ? name : null;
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

  return (
    <Card title={t('led.sleep.title')}>
      <select
        aria-label={t('led.sleep.title')}
        value={choice ?? ''}
        onChange={(e) => apply(e.target.value as Choice)}
        disabled={!settings}
        className="h-8 w-full px-2 rounded border border-ctl bg-card text-sm text-text disabled:opacity-50"
      >
        {choice == null ? <option value="">{t('led.sleep.other')}</option> : null}
        <option value="off">{t('led.sleep.off')}</option>
        <option value="auto">{t('led.mode.auto')}</option>
        {hasAnimation
          ? SLEEP_PRESETS.map((name) => (
              <option key={name} value={name}>
                {t(`led.preset.${name}`)}
              </option>
            ))
          : null}
      </select>
      <p className="text-sm text-mute mt-3">{t('led.sleep.body')}</p>
      <ErrorLine>{err}</ErrorLine>
    </Card>
  );
}
