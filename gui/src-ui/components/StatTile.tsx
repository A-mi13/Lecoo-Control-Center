interface StatTileProps {
  label: string;
  value: string | number;
  unit?: string;
  /** Small line under the value. */
  note?: string;
  history?: number[];
  warn?: boolean;
}

export function StatTile({ label, value, unit, note, history, warn }: StatTileProps) {
  return (
    <div className="bg-card border border-line rounded-lg px-4 py-3">
      <div className="text-xs text-mute">{label}</div>
      <div
        className={
          'font-display text-[28px] leading-9 font-semibold ' + (warn ? 'text-warn' : 'text-strong')
        }
      >
        {value}
        {unit ? <span className="text-sm text-mute font-normal ml-1">{unit}</span> : null}
      </div>
      <div className="h-4 text-xs text-mute">
        {note ?? (history && history.length > 1 ? <Sparkline values={history} /> : null)}
      </div>
    </div>
  );
}

function Sparkline({ values }: { values: number[] }) {
  const min = Math.min(...values);
  const max = Math.max(...values);
  // Fans wobble by a few dozen rpm at rest, don't blow that up to a mountain range
  const range = Math.max(max - min, 400);
  const base = (min + max) / 2 - range / 2;
  const points = values
    .map((v, i) => {
      const x = (i / (values.length - 1)) * 100;
      const y = 15 - ((v - base) / range) * 14;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');

  return (
    <svg viewBox="0 0 100 16" preserveAspectRatio="none" className="w-full h-4" aria-hidden>
      <polyline
        fill="none"
        stroke="var(--color-accent)"
        strokeWidth={1.5}
        vectorEffect="non-scaling-stroke"
        points={points}
      />
    </svg>
  );
}
