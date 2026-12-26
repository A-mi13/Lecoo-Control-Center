import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { Segment } from '@/components/Segment';
import { useTelemetryStore } from '@/stores/telemetry';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { useAdoptSettings, useDaemonSettings } from '@/hooks/useDaemonSettings';
import { useTemperature } from '@/hooks/useTemperature';
import { useBoostStore } from '@/stores/boost';
import { BoostCard } from './fans/BoostCard';

type FanArg = 'Cpu' | 'Gpu';
type FanMode = 'Auto' | 'Full';

/**
 * The daemon can report Turbo or Custom, which this page doesn't offer. Fold
 * them into the closest thing the segment can show rather than silently
 * claiming "Auto" — the fans are overridden either way.
 */
function toPageMode(daemonMode: string | undefined): FanMode | null {
  switch (daemonMode) {
    case 'Auto':
      return 'Auto';
    case 'Full':
    case 'Turbo':
    case 'Custom':
      return 'Full';
    default:
      return null;
  }
}

export default function Fans() {
  const { t } = useTranslation();
  const latest = useTelemetryStore((s) => s.latest);
  const caps = useCapabilitiesStore((s) => s.caps);
  const { settings, refresh } = useDaemonSettings();

  // Which fans this board actually exposes. Until capabilities arrive we
  // assume both, matching how the fork behaved before discovery existed.
  const hasCpuFan = caps ? caps.fans.some((f) => f.index === 'cpu') : true;
  const hasGpuFan = caps ? caps.fans.some((f) => f.index === 'gpu') : true;
  const noFans = caps != null && caps.fans.length === 0;

  const [cpuMode, setCpuMode] = useState<FanMode | null>(null);
  const [gpuMode, setGpuMode] = useState<FanMode | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<{ fan: FanArg; msg: string } | null>(null);

  // Seed from the daemon so switching tabs doesn't reset the display to Auto.
  useAdoptSettings(settings, busy, (s) => {
    const cpu = toPageMode(s.fanModeCpu);
    const gpu = toPageMode(s.fanModeGpu);
    if (cpu) setCpuMode(cpu);
    if (gpu) setGpuMode(gpu);
  });

  async function applyMode(fan: FanArg, m: FanMode) {
    setBusy(true);
    setErr(null);
    // Optimistic, but reverted below if the daemon rejects it.
    const prev = fan === 'Cpu' ? cpuMode : gpuMode;
    if (fan === 'Cpu') setCpuMode(m);
    else setGpuMode(m);
    try {
      await invoke('set_fan_mode', {
        fan,
        mode: m === 'Full' ? { kind: 'full' } : { kind: 'auto' },
      });
      // The daemon ends a running boost when a mode is picked
      useBoostStore.getState().set(null);
    } catch (e) {
      setErr({ fan, msg: String(e) });
      if (fan === 'Cpu') setCpuMode(prev);
      else setGpuMode(prev);
    } finally {
      setBusy(false);
      // Re-read the authoritative state either way.
      refresh();
    }
  }

  return (
    <div className="flex flex-col gap-5">
      <header>
        <h1 className="text-2xl font-semibold text-text-strong tracking-tight">
          {t('fans.title')}
        </h1>
        <p className="text-xs text-mute font-mono mt-0.5">{t('fans.subtitle')}</p>
      </header>

      {noFans ? (
        <Card title={t('fans.mode_title')}>
          <p className="text-xs text-mute font-mono">
            {t('fans.unsupported', { board: caps?.board ?? '' })}
          </p>
        </Card>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          {hasCpuFan ? (
            <FanColumn
              name="CPU"
              temp={latest?.cpuTempC ?? null}
              rpm={latest?.cpuFanRpm ?? null}
              tempLabel={t('fans.cpu_temp')}
              mode={cpuMode}
              onMode={(m) => applyMode('Cpu', m)}
              err={err?.fan === 'Cpu' ? err.msg : null}
              t={t}
            />
          ) : null}
          {hasGpuFan ? (
            <FanColumn
              name="GPU"
              temp={latest?.sysTempC ?? null}
              rpm={latest?.gpuFanRpm ?? null}
              tempLabel={t('fans.sys_temp')}
              mode={gpuMode}
              onMode={(m) => applyMode('Gpu', m)}
              err={err?.fan === 'Gpu' ? err.msg : null}
              t={t}
            />
          ) : null}
        </div>
      )}

      {noFans ? null : <BoostCard />}

      <Card title={t('fans.curve_disabled_title')}>
        <p className="text-sm text-text">{t('fans.curve_disabled_body')}</p>
      </Card>
    </div>
  );
}

interface ColumnProps {
  name: string;
  temp: number | null;
  rpm: number | null;
  tempLabel: string;
  /** null until the daemon's current mode has been read. */
  mode: FanMode | null;
  onMode: (m: FanMode) => void;
  err: string | null;
  t: (key: string) => string;
}

function FanColumn({ name, temp, rpm, tempLabel, mode, onMode, err, t }: ColumnProps) {
  const { convert, label } = useTemperature();
  return (
    <Card title={`${name} · ${t('fans.mode_title')}`}>
      <div className="grid grid-cols-2 gap-3 mb-4">
        <div>
          <div className="text-[10px] uppercase tracking-widest font-mono text-mute">
            {tempLabel}
          </div>
          <div className="text-2xl font-mono tabular-nums text-text-strong mt-1">
            {temp != null ? convert(temp) : '—'}
            <span className="text-sm text-mute ml-1">{label}</span>
          </div>
        </div>
        <div>
          <div className="text-[10px] uppercase tracking-widest font-mono text-mute">
            {t('fans.live_rpm')}
          </div>
          <div className="text-2xl font-mono tabular-nums text-text-strong mt-1">
            {rpm != null ? rpm : '—'}
            <span className="text-sm text-mute ml-1">rpm</span>
          </div>
        </div>
      </div>

      <Segment
        options={[
          { label: t('fans.mode.auto'), value: 'Auto' },
          { label: t('fans.mode.full'), value: 'Full' },
        ]}
        value={mode}
        onChange={onMode}
        size="sm"
      />
      <p className="text-xs text-text mt-3">
        {mode
          ? t(`fans.description.${mode.toLowerCase()}`)
          : t('common.reading_state')}
      </p>
      {err ? <p className="text-xs text-warn font-mono mt-2">{err}</p> : null}
    </Card>
  );
}
