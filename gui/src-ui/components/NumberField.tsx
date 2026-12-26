import { useEffect, useState } from 'react';

interface Props {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (v: number) => void;
  unit: string;
}

/** The way to set a value without dragging anything. */
export function NumberField({ label, value, min, max, onChange, unit }: Props) {
  // Kept as text while typing, "7" on the way to "75" must not be corrected
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);

  function commit(v: number) {
    if (Number.isFinite(v)) onChange(Math.max(min, Math.min(max, Math.round(v))));
    setDraft(String(value));
  }

  const button = 'w-8 h-full text-base text-text hover:bg-hover active:bg-sel disabled:opacity-50';
  return (
    <div className="flex items-center gap-2">
      <span className="text-sm text-mute">{label}</span>
      <div className="flex items-center h-8 border border-ctl rounded overflow-hidden focus-within:outline-2 focus-within:outline-strong focus-within:outline-offset-2">
        <button
          type="button"
          tabIndex={-1}
          aria-hidden
          className={button}
          disabled={value <= min}
          onClick={() => commit(value - 1)}
        >
          −
        </button>
        <input
          type="number"
          inputMode="numeric"
          aria-label={label}
          min={min}
          max={max}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => commit(draft === '' ? NaN : Number(draft))}
          onKeyDown={(e) => {
            if (e.key === 'Enter') commit(Number(draft));
            if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
              e.preventDefault();
              commit(value + (e.key === 'ArrowUp' ? 1 : -1));
            }
          }}
          className="w-9 text-center text-sm font-semibold text-strong bg-transparent outline-none"
        />
        <button
          type="button"
          tabIndex={-1}
          aria-hidden
          className={button}
          disabled={value >= max}
          onClick={() => commit(value + 1)}
        >
          +
        </button>
      </div>
      <span className="text-sm text-mute">{unit}</span>
    </div>
  );
}
