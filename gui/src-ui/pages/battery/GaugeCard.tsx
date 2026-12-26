import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Card } from '@/components/Card';
import { batteryStatus, capacityIsMeasured, hasLimit, usefulEta, type StatusInput } from './status';

const LOW_SOC = 20;

export function GaugeCard(props: StatusInput) {
  const { gauge, soc, limitMin, limitMax } = props;
  const { t, i18n } = useTranslation();
  const num = (v: number, digits = 0) =>
    v.toLocaleString(i18n.resolvedLanguage, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });

  const status = batteryStatus(props);
  const eta = usefulEta(gauge.etaMin);
  const watts = t('battery.gauge.watts', { v: num(Math.abs(gauge.powerW), 1) });
  const duration = eta
    ? eta.h > 0
      ? t('battery.gauge.duration', eta)
      : t('battery.gauge.duration_min', eta)
    : null;

  const headline = t(`battery.status.${status.kind}`);
  const detail = (() => {
    switch (status.kind) {
      case 'charging':
        if (!duration) return watts;
        return status.toLimit
          ? t('battery.status.charging_to_limit', { watts, duration, limit: limitMax })
          : t('battery.status.charging_to_full', { watts, duration });
      case 'discharging':
        return duration ? t('battery.status.discharging_left', { watts, duration }) : watts;
      case 'held':
        return t('battery.status.held_detail', { min: limitMin, max: limitMax });
      default:
        return null;
    }
  })();

  // Only figures the controller really measures
  const measured = capacityIsMeasured(gauge);
  const health = gauge.healthPct == null ? null : Math.min(100, Math.round(gauge.healthPct));

  return (
    <Card title={t('battery.gauge.title')}>
      <p className="text-lg font-semibold text-text-strong tracking-tight">{headline}</p>
      {detail ? <p className="text-sm text-text mt-0.5">{detail}</p> : null}

      <ChargeStrip
        soc={soc}
        limit={hasLimit(limitMin, limitMax) ? [limitMin, limitMax] : null}
        tone={
          status.kind === 'charging'
            ? 'ok'
            : status.kind === 'discharging' && soc <= LOW_SOC
              ? 'warn'
              : 'accent'
        }
        label={t('battery.gauge.level')}
      />

      <dl className="grid grid-cols-2 lg:grid-cols-4 gap-x-6 gap-y-5 mt-6">
        {measured ? (
          <Fact
            label={t('battery.gauge.health')}
            value={health == null ? '—' : `${health}%`}
            note={t('battery.gauge.capacity_of', {
              full: num(gauge.fullMah),
              design: num(gauge.designMah),
            })}
            meter={health}
          />
        ) : null}
        <Fact
          label={t('battery.gauge.cycles')}
          value={num(gauge.cycles)}
          note={t('battery.gauge.cycles_note')}
        />
        {measured ? (
          <Fact
            label={t('battery.gauge.energy')}
            value={t('battery.gauge.watt_hours', { v: num(gauge.remainingWh, 1) })}
            note={t('battery.gauge.energy_of', { v: num(gauge.fullWh, 1) })}
          />
        ) : null}
        <Fact
          label={t('battery.gauge.voltage')}
          value={t('battery.gauge.volts', { v: num(gauge.voltageMv / 1000, 2) })}
          note={
            gauge.cellMv
              ? t('battery.gauge.per_cell', { v: num(gauge.cellMv / 1000, 2) })
              : undefined
          }
        />
        {gauge.currentMa !== 0 ? (
          <Fact
            label={t(
              gauge.currentMa > 0 ? 'battery.gauge.power_in' : 'battery.gauge.power_out',
            )}
            value={watts}
            note={t('battery.gauge.amps', { v: num(Math.abs(gauge.currentMa) / 1000, 2) })}
          />
        ) : null}
      </dl>
    </Card>
  );
}

const TONES = { ok: 'bg-ok', warn: 'bg-warn', accent: 'bg-accent' };

/** The battery itself: how full it is and which part of it the limit leaves in use. */
function ChargeStrip({
  soc,
  limit,
  tone,
  label,
}: {
  soc: number;
  limit: [number, number] | null;
  tone: keyof typeof TONES;
  label: string;
}) {
  const level = Math.max(0, Math.min(100, soc));
  return (
    <div className="mt-5">
      <div className="flex items-center gap-1">
        <div
          role="meter"
          aria-label={label}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={level}
          className="relative flex-1 h-11 rounded-lg border-2 border-border bg-bg p-[3px]"
        >
          <div className="relative h-full overflow-hidden rounded-[4px]">
            {limit ? (
              // Above the limit the battery is off limits
              <div
                aria-hidden
                className="absolute inset-y-0 right-0"
                style={{
                  left: `${limit[1]}%`,
                  background:
                    'repeating-linear-gradient(135deg, var(--color-border) 0 2px, transparent 2px 7px)',
                }}
              />
            ) : null}
            <div
              className={`absolute inset-y-0 left-0 rounded-[4px] transition-[width] duration-500 motion-reduce:transition-none ${TONES[tone]}`}
              style={{ width: `${level}%` }}
            />
            {limit?.map((at) => (
              <div
                key={at}
                aria-hidden
                className="absolute inset-y-0 w-0.5 -translate-x-1/2 bg-text-strong ring-2 ring-bg-elev"
                style={{ left: `${at}%` }}
              />
            ))}
          </div>
        </div>
        <div aria-hidden className="w-1.5 h-5 rounded-r-md bg-border" />
      </div>
      {/* Same inner box as the bar above: border and padding, plus the terminal */}
      <div aria-hidden className="relative h-4 mt-1.5 ml-[5px] mr-[15px] text-xs text-mute tabular-nums">
        <span className="absolute left-0">0%</span>
        {limit?.map((at) => (
          <span
            key={at}
            className="absolute -translate-x-1/2 font-medium text-text"
            style={{ left: `${at}%` }}
          >
            {at}%
          </span>
        ))}
        {limit && limit[1] > 92 ? null : <span className="absolute right-0">100%</span>}
      </div>
    </div>
  );
}

function Fact({
  label,
  value,
  note,
  meter,
}: {
  label: string;
  value: ReactNode;
  note?: string;
  meter?: number | null;
}) {
  return (
    <div>
      <dt className="text-xs text-mute">{label}</dt>
      <dd className="mt-1">
        <span className="text-xl font-semibold text-text-strong tabular-nums">{value}</span>
        {meter != null ? (
          <span aria-hidden className="block h-1 rounded-full bg-border overflow-hidden mt-1.5 max-w-32">
            <span className="block h-full rounded-full bg-accent" style={{ width: `${meter}%` }} />
          </span>
        ) : null}
        {note ? <span className="block text-xs text-mute mt-1">{note}</span> : null}
      </dd>
    </div>
  );
}
