import { useMemo, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Button } from '@/components/Button';
import { Card } from '@/components/Card';
import { PowerRing } from '@/components/laptop/PowerRing';
import { ErrorLine, Page } from '@/components/Page';
import { Segment } from '@/components/Segment';
import { Slider } from '@/components/Slider';
import { useAdoptSettings, useDaemonSettings } from '@/hooks/useDaemonSettings';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { OverheatCard } from './led/OverheatCard';
import { SleepCard } from './led/SleepCard';
import {
  BRIGHTNESS_OPTIONS,
  BRIGHTNESS_PCT,
  DELAY_MS,
  DELAY_OPTIONS,
  PRESETS,
  PRESET_ORDER,
  presetOf,
  STEP_OPTIONS,
  type BreathConfig,
} from './led/presets';

type Mode = 'Auto' | 'Static' | 'Animation';

const MODES: Mode[] = ['Auto', 'Static', 'Animation'];

export default function LedRing() {
  const { t } = useTranslation();
  const caps = useCapabilitiesStore((s) => s.caps);
  const { settings, refresh } = useDaemonSettings();

  // Assume the full mode set until the daemon tells us otherwise.
  const hasRing = caps ? caps.ledOnOff || caps.ledBrightness : true;
  const hasBrightness = caps ? caps.ledBrightness : true;
  const hasAnimation = caps ? caps.ledAnimation : true;

  const [mode, setMode] = useState<Mode | null>(null);
  const [level, setLevel] = useState(128);
  const [config, setConfig] = useState<BreathConfig>(PRESETS.smooth);
  const [replay, setReplay] = useState(0);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useAdoptSettings(settings, busy, (s) => {
    const m = MODES.find((x) => x === s.ledMode);
    if (!m) return;
    setMode(m);
    if (s.ledStatic != null) setLevel(s.ledStatic);
    if (s.ledConfig) {
      const next = s.ledConfig;
      // Same effect, same object: the preview restarts when it changes
      setConfig((c) => (JSON.stringify(c) === JSON.stringify(next) ? c : next));
    }
  });

  /** Everything on this page ends up here, so mode and value always travel together. */
  async function apply(next: { mode: Mode; level?: number; config?: BreathConfig }) {
    const prev = { mode, level, config };
    const nextLevel = next.level ?? level;
    const nextConfig = next.config ?? config;
    setMode(next.mode);
    setLevel(nextLevel);
    setConfig(nextConfig);
    setBusy(true);
    setErr(null);
    try {
      await invoke('set_led_mode', {
        mode:
          next.mode === 'Auto'
            ? { kind: 'auto' }
            : next.mode === 'Static'
              ? { kind: 'custom', value: nextLevel }
              : { kind: 'animation', config: nextConfig },
      });
    } catch (e) {
      setErr(String(e));
      setMode(prev.mode);
      setLevel(prev.level);
      setConfig(prev.config);
    } finally {
      setBusy(false);
      refresh();
    }
  }

  const modeOptions = useMemo(
    () =>
      MODES.filter(
        (m) =>
          m === 'Auto' || (m === 'Static' && hasBrightness) || (m === 'Animation' && hasAnimation),
      ).map((m) => ({ value: m, label: t(`led.mode.${m.toLowerCase()}`) })),
    [t, hasBrightness, hasAnimation],
  );

  if (!hasRing) {
    return (
      <Page title={t('led.title')}>
        <Card>
          <p className="text-mute">{t('led.unsupported', { board: caps?.board ?? '' })}</p>
        </Card>
      </Page>
    );
  }

  const active = presetOf(config);
  const percent = `${Math.round((level / 255) * 100)}%`;

  return (
    <Page
      title={t('led.title')}
      note={t('led.subtitle')}
      action={
        <Segment
          label={t('led.title')}
          options={modeOptions}
          value={mode}
          onChange={(m) => apply({ mode: m })}
          busy={busy}
        />
      }
    >
      <Card>
        <div className="grid grid-cols-[300px_1fr] gap-5">
          <div className="relative">
            <PowerRing
              duty={
                mode === 'Animation'
                  ? BRIGHTNESS_PCT[config.max_brightness]
                  : mode === 'Static'
                    ? level / 255
                    : 1
              }
              effect={mode === 'Animation' ? config : null}
              replay={replay}
              label={t('led.preview')}
            />
          </div>

          <div className="min-w-0">
            {mode === 'Animation' ? (
              <>
                <div
                  role="radiogroup"
                  aria-label={t('led.mode.animation')}
                  aria-busy={busy || undefined}
                  className="grid grid-cols-3 gap-2"
                >
                  {PRESET_ORDER.map((name) => (
                    <button
                      key={name}
                      type="button"
                      role="radio"
                      aria-checked={active === name}
                      onClick={() =>
                        active === name
                          ? setReplay((n) => n + 1)
                          : apply({ mode: 'Animation', config: PRESETS[name] })
                      }
                      className={
                        'h-8 px-3 rounded border text-sm text-left transition-colors duration-100 ' +
                        (active === name
                          ? 'bg-sel border-accent ring-1 ring-accent text-strong font-semibold'
                          : 'border-line text-text hover:border-ctl hover:bg-hover')
                      }
                    >
                      {t(`led.preset.${name}`)}
                    </button>
                  ))}
                </div>
                <div className="flex items-center justify-between gap-4 mt-3">
                  <p className="text-sm text-mute">{t('led.no_charge')}</p>
                  <Button onClick={() => setReplay((n) => n + 1)}>{t('led.replay')}</Button>
                </div>
              </>
            ) : mode === 'Static' ? (
              <>
                <h2 className="text-sm font-semibold text-strong">{t('led.brightness')}</h2>
                <Slider
                  label={t('led.brightness')}
                  min={0}
                  max={255}
                  value={level}
                  onChange={setLevel}
                  onCommit={(v) => apply({ mode: 'Static', level: v })}
                  text={percent}
                />
                <p className="text-sm text-mute mt-2">{t('led.no_charge')}</p>
              </>
            ) : (
              <p className="text-sm text-text">
                {mode ? t('led.auto_body') : t('common.reading_state')}
              </p>
            )}
            <ErrorLine>{err}</ErrorLine>
          </div>
        </div>

        {mode === 'Animation' ? (
          <details className="mt-4 border-t border-line pt-3">
            <summary className="text-sm font-semibold text-accent-text w-fit rounded">
              {t('led.tune')}
            </summary>
            <div className="mt-3 flex flex-col gap-2">
              <TuneRow label={t('led.field.max_brightness')}>
                <Segment
                  label={t('led.field.max_brightness')}
                  options={BRIGHTNESS_OPTIONS}
                  value={config.max_brightness}
                  onChange={(v) =>
                    apply({ mode: 'Animation', config: { ...config, max_brightness: v } })
                  }
                  busy={busy}
                />
              </TuneRow>
              {(['step_up', 'step_down'] as const).map((field) => (
                <TuneRow key={field} label={t(`led.field.${field}`)}>
                  <Segment
                    label={t(`led.field.${field}`)}
                    options={STEP_OPTIONS.map((v) => ({
                      value: v,
                      label: t(`led.step.${v.toLowerCase()}`),
                    }))}
                    value={config[field]}
                    onChange={(v) =>
                      apply({ mode: 'Animation', config: { ...config, [field]: v } })
                    }
                    busy={busy}
                  />
                </TuneRow>
              ))}
              {(['delay_at_max', 'delay_at_min'] as const).map((field) => (
                <TuneRow key={field} label={t(`led.field.${field}`)}>
                  <Segment
                    label={t(`led.field.${field}`)}
                    options={DELAY_OPTIONS.map((v) => ({ value: v, label: pause(DELAY_MS[v], t) }))}
                    value={config[field]}
                    onChange={(v) =>
                      apply({ mode: 'Animation', config: { ...config, [field]: v } })
                    }
                    busy={busy}
                  />
                </TuneRow>
              ))}
            </div>
          </details>
        ) : null}
      </Card>

      <div className="grid grid-cols-2 gap-4">
        <SleepCard settings={settings} refresh={refresh} hasAnimation={hasAnimation} />
        <OverheatCard settings={settings} refresh={refresh} />
      </div>
    </Page>
  );
}

function pause(ms: number, t: (key: string, o: Record<string, unknown>) => string): string {
  return ms < 500 ? t('led.ms', { v: ms }) : t('led.sec', { v: ms / 1000 });
}

function TuneRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-3">
      <span className="text-sm text-text">{label}</span>
      {children}
    </div>
  );
}
