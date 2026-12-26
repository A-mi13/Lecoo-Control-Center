import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Slider } from '@/components/Slider';

/**
 * Narrower than this and the charger would switch on and off all the time.
 * Also the tightest gap among the daemon's own presets.
 */
export const MIN_GAP = 5;

/** Moves the other end along instead of letting the thumbs cross. */
export function clampRange(
  [min, max]: [number, number],
  moved: 'min' | 'max',
  [lo, hi]: [number, number],
): [number, number] {
  if (moved === 'min') {
    const m = Math.min(Math.max(min, lo), hi - MIN_GAP);
    return [m, Math.max(max, m + MIN_GAP)];
  }
  const m = Math.max(Math.min(max, hi), lo + MIN_GAP);
  return [Math.min(min, m - MIN_GAP), m];
}

interface Props {
  bounds: [number, number];
  /** Range currently in force, when it isn't one of the presets. */
  active: [number, number] | null;
  busy: boolean;
  onApply: (min: number, max: number) => void;
}

export function CustomRange({ bounds, active, busy, onApply }: Props) {
  const { t } = useTranslation();
  const [range, setRange] = useState<[number, number]>(active ?? [60, 80]);

  const [activeMin, activeMax] = active ?? [null, null];
  useEffect(() => {
    if (activeMin != null && activeMax != null) setRange([activeMin, activeMax]);
  }, [activeMin, activeMax]);

  const applied = active != null && active[0] === range[0] && active[1] === range[1];

  return (
    <div
      className={
        'mt-3 px-3 py-3 rounded-md border flex flex-col gap-3 ' +
        (active ? 'bg-accent-bg border-accent' : 'bg-bg border-border')
      }
    >
      <div>
        <div className="font-mono text-xs text-text-strong">{t('battery.custom.title')}</div>
        <p className="text-[11px] text-mute mt-0.5">{t('battery.custom.hint')}</p>
      </div>
      <Slider
        label={t('battery.custom.from')}
        min={bounds[0]}
        max={bounds[1]}
        value={range[0]}
        onChange={(v) => setRange((r) => clampRange([v, r[1]], 'min', bounds))}
        unit="%"
        disabled={busy}
      />
      <Slider
        label={t('battery.custom.to')}
        min={bounds[0]}
        max={bounds[1]}
        value={range[1]}
        onChange={(v) => setRange((r) => clampRange([r[0], v], 'max', bounds))}
        unit="%"
        disabled={busy}
      />
      <button
        type="button"
        onClick={() => onApply(range[0], range[1])}
        disabled={busy || applied}
        className="self-end px-3 py-1.5 text-[11px] font-mono uppercase tracking-wide rounded-md bg-accent text-white disabled:opacity-50"
      >
        {t('battery.custom.apply')}
      </button>
    </div>
  );
}
