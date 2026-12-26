import { useTranslation } from 'react-i18next';
import { Card } from '@/components/Card';
import type { BatteryGauge } from '@/stores/telemetry';

export function GaugeCard({ gauge }: { gauge: BatteryGauge }) {
  const { t } = useTranslation();

  const state =
    gauge.currentMa > 0 ? 'charging' : gauge.currentMa < 0 ? 'discharging' : 'idle';

  const eta =
    gauge.etaMin == null
      ? null
      : t('battery.gauge.duration', {
          h: Math.floor(gauge.etaMin / 60),
          m: gauge.etaMin % 60,
        });

  const wh = (v: number) => v.toFixed(1);

  const rows: [string, string][] = [
    [t('battery.gauge.state'), t(`battery.gauge.${state}`)],
    [t('battery.gauge.power'), state === 'idle' ? '—' : `${Math.abs(gauge.powerW).toFixed(1)} W`],
    [
      t(state === 'charging' ? 'battery.gauge.until_limit' : 'battery.gauge.until_empty'),
      eta ?? '—',
    ],
    [
      t('battery.gauge.remaining'),
      `${gauge.remainingMah} mAh · ${wh(gauge.remainingWh)} Wh`,
    ],
    [t('battery.gauge.full'), `${gauge.fullMah} mAh · ${wh(gauge.fullWh)} Wh`],
    [
      t('battery.gauge.voltage'),
      `${(gauge.voltageMv / 1000).toFixed(2)} V` +
        (gauge.cellMv ? ` · ${t('battery.gauge.per_cell', { v: (gauge.cellMv / 1000).toFixed(2) })}` : ''),
    ],
  ];

  return (
    <Card title={t('battery.gauge.title')}>
      <div className="grid grid-cols-2 gap-3 mb-3">
        <Figure
          label={t('battery.gauge.health')}
          // The design capacity is a firmware constant, so a fresh pack can
          // measure slightly above it. 100% is as healthy as it gets.
          value={gauge.healthPct != null ? Math.min(100, Math.round(gauge.healthPct)) : '—'}
          unit="%"
        />
        <Figure label={t('battery.gauge.cycles')} value={gauge.cycles} />
      </div>
      <dl>
        {rows.map(([label, value]) => (
          <div
            key={label}
            className="flex items-center justify-between gap-3 py-1.5 border-b border-border last:border-b-0"
          >
            <dt className="text-xs text-mute">{label}</dt>
            <dd className="text-xs font-mono tabular-nums text-text-strong">{value}</dd>
          </div>
        ))}
      </dl>
    </Card>
  );
}

function Figure({ label, value, unit }: { label: string; value: string | number; unit?: string }) {
  return (
    <div>
      <div className="text-xs text-mute">{label}</div>
      <div className="text-2xl font-mono tabular-nums text-text-strong mt-0.5">
        {value}
        {unit ? <span className="text-sm text-mute ml-0.5">{unit}</span> : null}
      </div>
    </div>
  );
}
