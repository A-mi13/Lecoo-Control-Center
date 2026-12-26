import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router-dom';
import { ChargeStrip } from '@/components/ChargeStrip';
import { LineChart, type Series } from '@/components/LineChart';
import { ErrorLine, Page } from '@/components/Page';
import { Segment } from '@/components/Segment';
import { StatTile } from '@/components/StatTile';
import { usePowerProfile } from '@/hooks/usePowerProfile';
import { useStale } from '@/hooks/useStale';
import { toUnit, useTemperature } from '@/hooks/useTemperature';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { useTelemetryStore, type TempRange } from '@/stores/telemetry';
import { batteryStatus, limitOf, statusInput, stripTone } from './battery/status';

const RANGES = [60, 300, 1800];
const SPARK_SAMPLES = 40;
const HOT_C = 90;

export default function Overview() {
  const { t } = useTranslation();
  const latest = useTelemetryStore((s) => s.latest);
  const history = useTelemetryStore((s) => s.history);
  const cpuRange = useTelemetryStore((s) => s.cpuRange);
  const sysRange = useTelemetryStore((s) => s.sysRange);
  const caps = useCapabilitiesStore((s) => s.caps);
  const { profiles, current, apply, busy, err } = usePowerProfile();
  const temp = useTemperature();
  const stale = useStale(latest);
  const [view, setView] = useState<'temp' | 'fans'>('temp');
  const [range, setRange] = useState(300);

  const hasFans = caps ? caps.fans.length > 0 : true;
  const spark = history.slice(-SPARK_SAMPLES);
  const rangeNote = (r: TempRange | null) =>
    r ? t('overview.range_note', { min: temp.convert(r.min), max: temp.convert(r.max) }) : undefined;

  const { unit } = temp;
  const series = useMemo<Series[]>(
    () =>
      view === 'temp'
        ? [
            { label: t('overview.cpu'), color: 'accent', pick: (s) => toUnit(s.cpuTempC, unit) },
            {
              label: t('overview.system'),
              color: 'violet',
              dashed: true,
              pick: (s) => toUnit(s.sysTempC, unit),
            },
          ]
        : [
            { label: t('overview.cpu_fan'), color: 'accent', pick: (s) => s.cpuFanRpm },
            {
              label: t('overview.gpu_fan'),
              color: 'violet',
              dashed: true,
              pick: (s) => s.gpuFanRpm,
            },
          ],
    [view, unit, t],
  );

  const input = latest ? statusInput(latest) : null;
  const status = input ? batteryStatus(input) : null;
  const limit = input ? limitOf(input) : null;

  return (
    <Page
      title={t('overview.title')}
      note={!latest ? t('overview.no_data') : stale ? t('overview.stale') : undefined}
      action={
        profiles.length ? (
          <Segment
            label={t('power.title')}
            options={profiles.map((p) => ({
              value: p,
              label: t(`power.profile.${p.toLowerCase()}`),
            }))}
            value={current}
            onChange={apply}
            busy={busy}
          />
        ) : null
      }
    >
      <ErrorLine>{err}</ErrorLine>

      <div className={'grid gap-4 ' + (hasFans ? 'grid-cols-4' : 'grid-cols-2')}>
        <StatTile
          label={t('overview.cpu')}
          value={latest ? temp.convert(latest.cpuTempC) : '—'}
          unit={temp.label}
          note={rangeNote(cpuRange)}
          warn={latest != null && latest.cpuTempC >= HOT_C}
        />
        <StatTile
          label={t('overview.system')}
          value={latest ? temp.convert(latest.sysTempC) : '—'}
          unit={temp.label}
          note={rangeNote(sysRange)}
        />
        {hasFans ? (
          <>
            <StatTile
              label={t('overview.cpu_fan')}
              value={latest ? latest.cpuFanRpm : '—'}
              unit={t('common.rpm')}
              history={spark.map((s) => s.cpuFanRpm)}
            />
            <StatTile
              label={t('overview.gpu_fan')}
              value={latest ? latest.gpuFanRpm : '—'}
              unit={t('common.rpm')}
              history={spark.map((s) => s.gpuFanRpm)}
            />
          </>
        ) : null}
      </div>

      <section className="bg-card border border-line rounded-lg p-4">
        <div className="flex items-center justify-between gap-4 mb-3">
          {hasFans ? (
            <Segment
              label={t('overview.chart.show')}
              options={[
                { value: 'temp', label: t('overview.chart.temp') },
                { value: 'fans', label: t('overview.chart.fans') },
              ]}
              value={view}
              onChange={setView}
            />
          ) : (
            <h2 className="text-sm font-semibold text-strong">{t('overview.chart.temp')}</h2>
          )}
          <Segment
            label={t('overview.chart.period')}
            options={RANGES.map((s) => ({
              value: s,
              label: t('common.minutes', { m: s / 60 }),
            }))}
            value={range}
            onChange={setRange}
          />
        </div>
        <LineChart
          samples={history}
          rangeSeconds={range}
          series={series}
          unit={view === 'temp' ? temp.label : t('common.rpm')}
          minSpan={view === 'temp' ? 20 : 1000}
        />
      </section>

      {latest && status ? (
        <Link
          to="/battery"
          className="grid grid-cols-[auto_1fr_auto] items-center gap-5 bg-card border border-line rounded-lg px-4 py-3 hover:border-ctl hover:bg-hover transition-colors duration-100"
        >
          <span className="text-sm font-semibold text-strong">
            {t('battery.title')} {latest.batteryPercent}%
          </span>
          <ChargeStrip
            compact
            soc={latest.batteryPercent}
            limit={limit}
            tone={stripTone(status, latest.batteryPercent)}
          />
          <span className="text-sm text-mute">
            {status === 'held' && limit
              ? t('overview.held', { max: limit[1] })
              : t(`battery.status.${status}`)}
          </span>
        </Link>
      ) : null}
    </Page>
  );
}
