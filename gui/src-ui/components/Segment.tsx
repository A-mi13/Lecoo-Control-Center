import { useRef, type KeyboardEvent } from 'react';

type SegmentValue = string | number;

interface Option<T extends SegmentValue> {
  label: string;
  value: T;
}

interface Props<T extends SegmentValue> {
  options: Option<T>[];
  /**
   * null means "not known yet" — nothing is highlighted. Pages use this while
   * they read the daemon's real state, so no option is falsely shown as active.
   */
  value: T | null;
  onChange: (v: T) => void;
  /** Names the group for screen readers. */
  label: string;
  disabled?: boolean;
  /** A change is on its way: clicks are ignored, but nothing fades or loses focus. */
  busy?: boolean;
}

export function Segment<T extends SegmentValue>({
  options,
  value,
  onChange,
  label,
  disabled,
  busy,
}: Props<T>) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const activeIndex = options.findIndex((o) => o.value === value);

  function choose(index: number) {
    const option = options[index];
    if (option && !busy && !disabled && option.value !== value) onChange(option.value);
  }

  function onKeyDown(e: KeyboardEvent, index: number) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = (index + step + options.length) % options.length;
    refs.current[next]?.focus();
    choose(next);
  }

  return (
    <div
      role="radiogroup"
      aria-label={label}
      aria-busy={busy || undefined}
      className={
        'inline-flex gap-0.5 bg-bg border border-line p-0.5 rounded-md ' +
        (disabled ? 'opacity-50' : '')
      }
    >
      {options.map((opt, i) => {
        const active = i === activeIndex;
        return (
          <button
            key={opt.value}
            ref={(el) => {
              refs.current[i] = el;
            }}
            type="button"
            role="radio"
            aria-checked={active}
            // One tab stop for the group, the arrows move inside it
            tabIndex={active || (activeIndex < 0 && i === 0) ? 0 : -1}
            onClick={() => choose(i)}
            onKeyDown={(e) => onKeyDown(e, i)}
            disabled={disabled}
            className={
              'h-7 px-3 rounded text-sm whitespace-nowrap transition-colors duration-100 ' +
              (active
                ? 'bg-accent text-on-accent font-semibold'
                : 'text-mute hover:text-strong hover:bg-hover')
            }
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
