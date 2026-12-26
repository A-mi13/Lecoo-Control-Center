import type { CSSProperties } from 'react';

interface Props {
  /** Names the slider for screen readers. */
  label: string;
  min: number;
  max: number;
  step?: number;
  value: number;
  onChange: (v: number) => void;
  /** Called when the thumb is let go: only then is anything sent to the hardware. */
  onCommit?: (v: number) => void;
  /** What to show next to the slider, the raw value otherwise. */
  text?: string;
  disabled?: boolean;
}

const VALUE_KEYS = new Set([
  'ArrowLeft',
  'ArrowRight',
  'ArrowUp',
  'ArrowDown',
  'Home',
  'End',
  'PageUp',
  'PageDown',
]);

export function Slider({
  label,
  min,
  max,
  step = 1,
  value,
  onChange,
  onCommit,
  text,
  disabled,
}: Props) {
  const pct = Math.max(0, Math.min(100, ((value - min) / (max - min)) * 100));
  const shown = text ?? String(value);
  return (
    <div className={'flex items-center gap-3 ' + (disabled ? 'opacity-50' : '')}>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
        onPointerUp={() => onCommit?.(value)}
        onKeyUp={(e) => {
          // Not on Tab: just passing through would apply the value
          if (VALUE_KEYS.has(e.key)) onCommit?.(value);
        }}
        className="lc-slider flex-1"
        style={{ '--lc-slider-pct': pct } as CSSProperties}
        aria-label={label}
        aria-valuetext={shown}
      />
      <span className="text-sm font-semibold text-strong min-w-12 text-right">{shown}</span>
    </div>
  );
}
