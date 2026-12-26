import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { KeyboardDeck } from '@/components/laptop/KeyboardDeck';
import { ErrorLine, Page } from '@/components/Page';
import { Segment } from '@/components/Segment';
import { Slider } from '@/components/Slider';
import { useAdoptSettings, useDaemonSettings } from '@/hooks/useDaemonSettings';
import { useCapabilitiesStore } from '@/stores/capabilities';

type Preset = 'Off' | 'Low' | 'Medium' | 'High';

const PRESETS: Preset[] = ['Off', 'Low', 'Medium', 'High'];
const PRESET_LEVELS: Record<Preset, number> = {
  Off: 0,
  Low: 85,
  Medium: 170,
  High: 255,
};

export default function Keyboard() {
  const { t } = useTranslation();
  const caps = useCapabilitiesStore((s) => s.caps);
  const { settings, refresh } = useDaemonSettings();

  // Until capabilities arrive, assume the full control set (pre-discovery
  // behaviour). Once known, hide what the board can't do.
  const hasBacklight = caps ? caps.kbdOnOff || caps.kbdLevels : true;
  const hasLevels = caps ? caps.kbdLevels : true;
  const hasCustom = caps ? caps.kbdCustom : true;

  const [preset, setPreset] = useState<Preset | null>(null);
  const [level, setLevel] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  // Adopt the daemon's level. A Custom level clears the preset selection and
  // seeds the slider with the real value.
  useAdoptSettings(settings, busy, (s) => {
    const known = PRESETS.find((p) => p === s.keyboardBacklight);
    if (known) {
      setPreset(known);
      setLevel(PRESET_LEVELS[known]);
    } else if (s.keyboardBacklight === 'Custom') {
      setPreset(null);
      setLevel(s.keyboardCustom ?? 0);
    }
  });

  async function apply(next: Preset | null, value: number) {
    const prev = { preset, level };
    setPreset(next);
    setLevel(value);
    setBusy(true);
    setErr(null);
    try {
      await invoke('set_keyboard_backlight', {
        level: next ? { kind: next.toLowerCase() } : { kind: 'custom', value },
      });
    } catch (e) {
      setErr(String(e));
      setPreset(prev.preset);
      setLevel(prev.level);
    } finally {
      setBusy(false);
      refresh();
    }
  }

  const percent = `${Math.round(((level ?? 0) / 255) * 100)}%`;

  return (
    <Page title={t('keyboard.title')}>
      {!hasBacklight ? (
        <Card>
          <p className="text-mute">{t('keyboard.unsupported', { board: caps?.board ?? '' })}</p>
        </Card>
      ) : (
        <Card title={t('keyboard.brightness')}>
          <KeyboardDeck
            duty={(level ?? 0) / 255}
            label={t('keyboard.preview', { percent })}
          />
          <div className="flex items-center gap-6 mt-5">
            {hasLevels ? (
              // No fallback to Off: that would highlight it before the real
              // level is known, or while a custom one is set.
              <Segment
                label={t('keyboard.brightness')}
                options={PRESETS.map((p) => ({
                  value: p,
                  label: t(`keyboard.presets.${p.toLowerCase()}`),
                }))}
                value={preset}
                onChange={(p) => apply(p, PRESET_LEVELS[p])}
                busy={busy}
              />
            ) : null}
            {hasCustom ? (
              <div className="flex-1">
                <Slider
                  label={t('keyboard.fine')}
                  min={0}
                  max={255}
                  value={level ?? 0}
                  onChange={(v) => {
                    setPreset(null);
                    setLevel(v);
                  }}
                  onCommit={(v) => apply(null, v)}
                  text={percent}
                  disabled={level == null}
                />
              </div>
            ) : null}
          </div>
          <ErrorLine>{err}</ErrorLine>
        </Card>
      )}
    </Page>
  );
}
