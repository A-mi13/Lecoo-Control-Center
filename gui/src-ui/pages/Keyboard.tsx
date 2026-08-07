import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { Segment } from '@/components/Segment';
import { Slider } from '@/components/Slider';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { useDaemonSettings } from '@/hooks/useDaemonSettings';

type Preset = 'Off' | 'Low' | 'Medium' | 'High';

const PRESET_LEVELS: Record<Preset, number> = {
  Off: 0,
  Low: 85,
  Medium: 170,
  High: 255,
};

function isPreset(v: string): v is Preset {
  return v === 'Off' || v === 'Low' || v === 'Medium' || v === 'High';
}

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
  const [custom, setCustom] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  // Adopt the daemon's level. A Custom level clears the preset selection and
  // seeds the slider with the real value.
  useEffect(() => {
    if (busy || !settings) return;
    const level = settings.keyboardBacklight;
    if (isPreset(level)) {
      setPreset(level);
      setCustom(PRESET_LEVELS[level]);
    } else if (level === 'Custom') {
      setPreset(null);
      setCustom(settings.keyboardCustom ?? 0);
    }
  }, [settings, busy]);

  const previewOpacity = (custom ?? 0) / 255;

  async function applyPreset(p: Preset) {
    setBusy(true);
    setErr(null);
    const prevPreset = preset;
    const prevCustom = custom;
    setPreset(p);
    setCustom(PRESET_LEVELS[p]);
    try {
      await invoke('set_keyboard_backlight', {
        level: { kind: p.toLowerCase() },
      });
    } catch (e) {
      setErr(String(e));
      setPreset(prevPreset);
      setCustom(prevCustom);
    } finally {
      setBusy(false);
      refresh();
    }
  }

  async function commitCustom(value: number) {
    setBusy(true);
    setErr(null);
    const prevPreset = preset;
    setPreset(null);
    try {
      await invoke('set_keyboard_backlight', {
        level: { kind: 'custom', value },
      });
    } catch (e) {
      setErr(String(e));
      setPreset(prevPreset);
    } finally {
      setBusy(false);
      refresh();
    }
  }

  const presetOptions: { label: string; value: Preset }[] = (
    ['Off', 'Low', 'Medium', 'High'] as Preset[]
  ).map((p) => ({
    label: t(`keyboard.presets.${p.toLowerCase()}`),
    value: p,
  }));

  return (
    <div className="flex flex-col gap-5">
      <header>
        <h1 className="text-2xl font-semibold text-text-strong tracking-tight">
          {t('keyboard.title')}
        </h1>
        <p className="text-xs text-mute font-mono mt-0.5">{t('keyboard.subtitle')}</p>
      </header>

      {!hasBacklight ? (
        <Card title={t('keyboard.preset_label')}>
          <p className="text-xs text-mute font-mono">
            {t('keyboard.unsupported', { board: caps?.board ?? '' })}
          </p>
        </Card>
      ) : (
        <>
          {hasLevels ? (
            <Card title={t('keyboard.preset_label')}>
              {/* No `?? 'Off'` fallback: that would highlight Off before the
                  daemon's real level arrives, or while a Custom level is set. */}
              <Segment
                options={presetOptions}
                value={preset}
                onChange={(v) => applyPreset(v)}
                disabled={custom == null}
              />
              {err && !hasCustom ? (
                <p className="text-xs text-warn font-mono mt-3">{err}</p>
              ) : null}
            </Card>
          ) : null}

          {hasCustom ? (
            <Card title={t('keyboard.custom_label')}>
              <Slider
                min={0}
                max={255}
                value={custom ?? 0}
                onChange={setCustom}
                onCommit={commitCustom}
                unit="/255"
              />
              {err ? <p className="text-xs text-warn font-mono mt-3">{err}</p> : null}
            </Card>
          ) : null}

          <Card title={t('keyboard.preview_label')}>
            <KeyboardPreview opacity={previewOpacity} />
          </Card>
        </>
      )}
    </div>
  );
}

function KeyboardPreview({ opacity }: { opacity: number }) {
  const rows = [12, 12, 11];
  return (
    <div className="flex flex-col gap-1.5 select-none">
      {rows.map((count, rIdx) => (
        <div key={rIdx} className="flex gap-1">
          {Array.from({ length: count }).map((_, kIdx) => (
            <div
              key={kIdx}
              className="h-6 flex-1 rounded-sm border border-border"
              style={{
                background: `rgba(88, 166, 255, ${opacity.toFixed(3)})`,
                boxShadow:
                  opacity > 0
                    ? `0 0 ${4 + opacity * 6}px rgba(88,166,255,${(opacity * 0.6).toFixed(3)})`
                    : 'none',
              }}
            />
          ))}
        </div>
      ))}
    </div>
  );
}
