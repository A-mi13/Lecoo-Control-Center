import { useTranslation } from 'react-i18next';

const TONES = { ok: 'bg-ok', warn: 'bg-warn', accent: 'bg-accent' };
export type StripTone = keyof typeof TONES;

interface Props {
  soc: number;
  limit: [number, number] | null;
  tone: StripTone;
  /** Thinner and without the scale, for the overview. */
  compact?: boolean;
  /** Puts a thumb on each end of the limit. Nothing is applied by moving them. */
  onEdit?: (end: 'min' | 'max', value: number) => void;
}

/** The battery itself: how full it is and which part of it the limit leaves in use. */
export function ChargeStrip({ soc, limit, tone, compact, onEdit }: Props) {
  const { t } = useTranslation();
  const level = Math.max(0, Math.min(100, soc));

  return (
    <div>
      <div className="flex items-center gap-1">
        <div
          className={
            'relative flex-1 border border-ctl bg-bg p-[3px] ' +
            (compact ? 'h-5 rounded' : 'h-11 rounded-md')
          }
        >
          <div className="relative h-full">
            <div
              role="meter"
              aria-label={t('battery.level')}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={level}
              className="absolute inset-0 rounded-[3px] overflow-hidden"
            >
              {limit ? (
                // Above the limit the battery is off limits
                <div
                  className="absolute inset-y-0 right-0"
                  style={{
                    left: `${limit[1]}%`,
                    background:
                      'repeating-linear-gradient(135deg, var(--color-line) 0 2px, transparent 2px 7px)',
                  }}
                />
              ) : null}
              <div
                className={`lc-fill absolute inset-y-0 left-0 rounded-[3px] ${TONES[tone]}`}
                style={{ width: `${level}%` }}
              />
              {limit && !onEdit
                ? limit.map((at) => (
                    <div
                      key={at}
                      className="absolute inset-y-0 w-0.5 -translate-x-1/2 bg-strong ring-1 ring-card"
                      style={{ left: `${at}%` }}
                    />
                  ))
                : null}
            </div>
            {limit && onEdit
              ? (['min', 'max'] as const).map((end, i) => (
                  <input
                    key={end}
                    type="range"
                    min={0}
                    max={100}
                    value={limit[i]}
                    onChange={(e) => onEdit(end, Number(e.target.value))}
                    aria-label={t(end === 'min' ? 'battery.custom.from' : 'battery.custom.to')}
                    aria-valuetext={`${limit[i]}%`}
                    // Half a thumb wider on both sides, so its centre is the value
                    className="lc-range absolute -inset-y-1 -left-2 w-[calc(100%+16px)]"
                  />
                ))
              : null}
          </div>
        </div>
        <div className={'w-1.5 rounded-r bg-ctl ' + (compact ? 'h-2' : 'h-4')} />
      </div>
      {compact ? null : (
        // Same inner box as the bar above: border and padding, plus the terminal
        <div aria-hidden className="relative h-4 mt-1.5 ml-1 mr-[14px] text-xs text-mute">
          {limit && limit[0] < 6 ? null : <span className="absolute left-0">0%</span>}
          {limit?.map((at, i) => (
            <span
              key={i}
              className="absolute -translate-x-1/2 font-semibold text-text"
              style={{ left: `${at}%` }}
            >
              {at}%
            </span>
          ))}
          {limit && limit[1] > 92 ? null : <span className="absolute right-0">100%</span>}
        </div>
      )}
    </div>
  );
}
