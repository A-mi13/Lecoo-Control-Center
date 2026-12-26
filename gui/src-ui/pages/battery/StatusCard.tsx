import { useTranslation } from 'react-i18next';
import { Card } from '@/components/Card';
import { ChargeStrip } from '@/components/ChargeStrip';
import type { TelemetrySample } from '@/stores/telemetry';
import {
  batteryStatus,
  capacityIsMeasured,
  limitOf,
  statusInput,
  stripTone,
  usefulEta,
} from './status';

interface Props {
  sample: TelemetrySample;
  /** The range being edited, shown on the bar instead of the one in force. */
  draft: [number, number] | null;
  onEdit: (end: 'min' | 'max', value: number) => void;
}

export function StatusCard({ sample, draft, onEdit }: Props) {
  const { t, i18n } = useTranslation();
  const num = (v: number, digits = 0) =>
    v.toLocaleString(i18n.resolvedLanguage, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });

  const input = statusInput(sample);
  const status = batteryStatus(input);
  const limit = limitOf(input);
  const gauge = sample.battery;

  const watts = gauge ? t('battery.watts', { v: num(Math.abs(gauge.powerW), 1) }) : null;
  const eta = usefulEta(gauge?.etaMin ?? null);
  const duration = eta ? t(eta.h > 0 ? 'battery.duration' : 'battery.duration_min', eta) : null;

  const detail = (() => {
    if (status === 'held' && limit) {
      return t('battery.status.held_detail', { min: limit[0], max: limit[1] });
    }
    if (status === 'charging' && watts) {
      if (!duration) return watts;
      return limit
        ? t('battery.status.charging_to_limit', { watts, duration, limit: limit[1] })
        : t('battery.status.charging_to_full', { watts, duration });
    }
    if (status === 'discharging' && watts) {
      return duration ? t('battery.status.discharging_left', { watts, duration }) : watts;
    }
    return null;
  })();

  // Only figures the controller really measures
  const facts: [string, string][] = [];
  if (gauge) {
    if (capacityIsMeasured(gauge) && gauge.healthPct != null) {
      facts.push([
        t('battery.fact.health'),
        t('battery.fact.health_value', {
          pct: Math.min(100, Math.round(gauge.healthPct)),
          full: num(gauge.fullMah),
          design: num(gauge.designMah),
        }),
      ]);
    }
    facts.push([t('battery.fact.cycles'), num(gauge.cycles)]);
    facts.push([
      t('battery.fact.voltage'),
      t('battery.fact.volts', { v: num(gauge.voltageMv / 1000, 2) }),
    ]);
    if (capacityIsMeasured(gauge)) {
      facts.push([
        t('battery.fact.energy'),
        t('battery.fact.watt_hours', { v: num(gauge.remainingWh, 1), full: num(gauge.fullWh, 1) }),
      ]);
    }
  }

  return (
    <Card>
      <div className="flex items-start justify-between gap-6 mb-4">
        <div>
          <h2 className="text-xl leading-7 font-semibold text-strong">
            {t(`battery.status.${status}`)}
          </h2>
          {detail ? <p className="text-sm text-text mt-0.5">{detail}</p> : null}
        </div>
        <div className="font-display text-[28px] leading-9 font-semibold text-strong">
          {sample.batteryPercent}%
        </div>
      </div>

      <ChargeStrip
        soc={sample.batteryPercent}
        limit={draft ?? limit}
        tone={stripTone(status, sample.batteryPercent)}
        onEdit={draft ? onEdit : undefined}
      />

      {facts.length ? (
        <dl className="flex flex-wrap gap-x-8 gap-y-1 mt-4 text-sm">
          {facts.map(([label, value]) => (
            <div key={label} className="flex gap-2">
              <dt className="text-mute">{label}</dt>
              <dd className="font-semibold text-strong">{value}</dd>
            </div>
          ))}
        </dl>
      ) : null}
    </Card>
  );
}
