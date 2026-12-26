import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useTelemetryStore, type TempRange } from '@/stores/telemetry';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { useDaemonSettings } from '@/hooks/useDaemonSettings';
import { useTemperature } from '@/hooks/useTemperature';
import { StatTile } from '@/components/StatTile';
import { TempChart } from '@/components/TempChart';
import { ProfileSwitcher, type PowerProfile } from '@/components/ProfileSwitcher';

function isProfile(v: string): v is PowerProfile {
  return v === 'Silent' || v === 'Default' || v === 'Performance';
}

type RangeKey = '30s' | '60s' | '5m' | '30m';
const RANGE_SECONDS: Record<RangeKey, number> = {
  '30s': 30,
  '60s': 60,
  '5m': 300,
  '30m': 1800,
};
const RANGE_ORDER: RangeKey[] = ['30s', '60s', '5m', '30m'];

const SPARK_WINDOW = 60; // last 60 samples ≈ 1 minute @ 1 Hz

export default function Overview() {
  const { t } = useTranslation();
  const latest = useTelemetryStore((s) => s.latest);
  const history = useTelemetryStore((s) => s.history);
  const cpuRange = useTelemetryStore((s) => s.cpuRange);
  const sysRange = useTelemetryStore((s) => s.sysRange);
  const caps = useCapabilitiesStore((s) => s.caps);
  const { settings } = useDaemonSettings();
  const [profile, setProfile] = useState<PowerProfile | null>(null);
  const temp = useTemperature();
  const [range, setRange] = useState<RangeKey>('60s');

  // Reflect the daemon's actual profile rather than assuming Default.
  useEffect(() => {
    if (!settings) return;
    if (isProfile(settings.powerProfile)) setProfile(settings.powerProfile);
  }, [settings]);

  const rangeNote = (r: TempRange | null) =>
    r ? t('overview.stat.range', { min: temp.convert(r.min), max: temp.convert(r.max) }) : undefined;

  const spark = useMemo(() => history.slice(-SPARK_WINDOW), [history]);
  const cpuSpark = useMemo(() => spark.map((s) => s.cpuTempC), [spark]);
  const sysSpark = useMemo(() => spark.map((s) => s.sysTempC), [spark]);
  const cpuFanSpark = useMemo(() => spark.map((s) => s.cpuFanRpm), [spark]);
  const gpuFanSpark = useMemo(() => spark.map((s) => s.gpuFanRpm), [spark]);

  // Ticks on its own: computed from `latest` alone it was always 0, and stayed
  // 0 when samples stopped coming.
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const ageSec = latest ? Math.max(0, Math.floor((now - latest.timestampMs) / 1000)) : null;

  return (
    <div className="flex flex-col gap-5">
      <header className="flex items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold text-text-strong tracking-tight">
            {t('overview.title')}
          </h1>
          <p className="text-xs text-mute font-mono mt-0.5">
            {t('overview.subtitle')}
            {ageSec !== null ? ` · ${t('overview.updated', { secs: ageSec })}` : ''}
          </p>
        </div>
        <ProfileSwitcher
          current={profile}
          onChange={setProfile}
          available={caps?.powerProfiles.filter(isProfile)}
        />
      </header>

      {!latest ? (
        <div className="bg-bg-elev border border-border rounded-xl px-4 py-6 text-mute font-mono text-xs">
          {t('overview.no_data')}
        </div>
      ) : null}

      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        <StatTile
          label={t('overview.stat.cpu')}
          value={latest ? temp.convert(latest.cpuTempC) : '—'}
          unit={temp.label}
          note={rangeNote(cpuRange)}
          history={cpuSpark}
          color="var(--color-warn)"
          variant={latest && latest.cpuTempC >= 85 ? 'warn' : 'default'}
        />
        <StatTile
          label={t('overview.stat.system')}
          value={latest ? temp.convert(latest.sysTempC) : '—'}
          unit={temp.label}
          note={rangeNote(sysRange)}
          history={sysSpark}
          color="var(--color-accent)"
        />
        <StatTile
          label={t('overview.stat.cpu_fan')}
          value={latest ? latest.cpuFanRpm : '—'}
          unit="rpm"
          history={cpuFanSpark}
          color="var(--color-purple)"
        />
        <StatTile
          label={t('overview.stat.gpu_fan')}
          value={latest ? latest.gpuFanRpm : '—'}
          unit="rpm"
          history={gpuFanSpark}
          color="var(--color-purple)"
        />
      </div>

      <div className="bg-bg-elev border border-border rounded-xl p-4">
        <div className="flex items-center justify-between mb-3">
          <span className="text-[11px] font-mono uppercase tracking-widest text-mute">
            {t('overview.chart.title')}
          </span>
          <RangePills value={range} onChange={setRange} t={t} />
        </div>
        <TempChart samples={history} rangeSeconds={RANGE_SECONDS[range]} />
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
        <FansSummaryCard
          title={t('overview.fans.title')}
          cpu={latest?.cpuFanRpm ?? 0}
          gpu={latest?.gpuFanRpm ?? 0}
        />
        <BatteryCard
          title={t('overview.battery.title')}
          percent={latest?.batteryPercent ?? null}
          limitMin={latest?.charge.limitMin ?? 0}
          limitMax={latest?.charge.limitMax ?? 0}
          acConnected={latest?.acConnected ?? null}
          currentMa={latest?.battery?.currentMa ?? null}
          t={t}
        />
      </div>
    </div>
  );
}

function RangePills({
  value,
  onChange,
  t,
}: {
  value: RangeKey;
  onChange: (k: RangeKey) => void;
  t: (key: string) => string;
}) {
  return (
    <div className="inline-flex gap-0.5 bg-bg border border-border p-0.5 rounded-md">
      {RANGE_ORDER.map((k) => {
        const active = k === value;
        return (
          <button
            key={k}
            type="button"
            onClick={() => onChange(k)}
            className={
              'px-2.5 py-1 text-[10px] font-mono uppercase tracking-wide rounded ' +
              (active ? 'bg-accent text-white' : 'text-mute hover:text-text')
            }
          >
            {t(`overview.chart.range.${k}`)}
          </button>
        );
      })}
    </div>
  );
}

function FansSummaryCard({
  title,
  cpu,
  gpu,
}: {
  title: string;
  cpu: number;
  gpu: number;
}) {
  // Scale of the bar only: an N155A reaches about 6530 rpm on boost.
  const max = 6600;
  const cpuPct = Math.min(100, (cpu / max) * 100);
  const gpuPct = Math.min(100, (gpu / max) * 100);

  return (
    <div className="bg-bg-elev border border-border rounded-xl p-4 flex flex-col gap-3">
      <span className="text-[11px] font-mono uppercase tracking-widest text-mute">{title}</span>
      <FanBar label="CPU" rpm={cpu} pct={cpuPct} />
      <FanBar label="GPU" rpm={gpu} pct={gpuPct} />
    </div>
  );
}

function FanBar({ label, rpm, pct }: { label: string; rpm: number; pct: number }) {
  return (
    <div>
      <div className="flex justify-between text-[11px] font-mono mb-1">
        <span className="text-mute">{label}</span>
        <span className="text-text-strong tabular-nums">{rpm} rpm</span>
      </div>
      <div className="h-1.5 bg-bg rounded-full overflow-hidden border border-border">
        <div
          className="h-full bg-linear-to-r from-accent to-purple transition-[width] duration-500"
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}

interface BatteryCardProps {
  title: string;
  percent: number | null;
  limitMin: number;
  limitMax: number;
  acConnected: boolean | null;
  /** Gauge current, null when the board has no gauge. */
  currentMa: number | null;
  t: (key: string) => string;
}

function BatteryCard({
  title,
  percent,
  limitMin,
  limitMax,
  acConnected,
  currentMa,
  t,
}: BatteryCardProps) {
  const value = percent ?? 0;
  // (0, 0) is what FlexiCharger reports for "Full capacity" — no limit set.
  const hasLimit = limitMax > 0 && limitMax < 100;
  const atLimit = hasLimit && value >= limitMax;
  // The gauge knows. Without one, guess from the adapter and the limit.
  const charging =
    currentMa != null
      ? currentMa > 0
      : acConnected === true && !atLimit && value < 100;

  const barColor = atLimit
    ? 'from-ok to-accent'
    : value <= 20
      ? 'from-warn to-purple'
      : 'from-accent to-purple';

  const statusKey = charging
    ? 'overview.battery.charging'
    : atLimit
      ? 'overview.battery.at_limit'
      : acConnected === true
        ? 'overview.battery.plugged'
        : acConnected === false
          ? 'overview.battery.on_battery'
          : 'overview.battery.unknown';

  return (
    <div className="bg-bg-elev border border-border rounded-xl p-4 flex flex-col gap-3">
      <div className="flex items-center justify-between">
        <span className="text-[11px] font-mono uppercase tracking-widest text-mute">{title}</span>
        {hasLimit ? (
          <span className="text-[10px] font-mono text-mute">
            {limitMin}–{limitMax}%
          </span>
        ) : null}
      </div>

      <div className="flex items-baseline gap-2">
        <span className="text-3xl font-mono tabular-nums text-text-strong">
          {percent != null ? value : '—'}
        </span>
        <span className="text-sm text-mute font-mono">%</span>
        {charging ? (
          <span
            aria-hidden
            title={t('overview.battery.charging')}
            className="text-ok text-base leading-none ml-1"
          >
            ⚡
          </span>
        ) : null}
      </div>

      <div className="h-2 bg-bg rounded-full overflow-hidden border border-border relative">
        <div
          className={`h-full bg-linear-to-r ${barColor} transition-[width] duration-500`}
          style={{ width: `${Math.min(100, Math.max(0, value))}%` }}
        />
        {hasLimit ? (
          <div
            aria-hidden
            className="absolute top-0 bottom-0 w-px bg-text-strong/40"
            style={{ left: `${Math.min(100, limitMax)}%` }}
            title={`${t('overview.battery.limit_mark')}: ${limitMax}%`}
          />
        ) : null}
      </div>

      <span className="text-[10px] font-mono text-mute">
        {t(statusKey)}
      </span>
    </div>
  );
}
