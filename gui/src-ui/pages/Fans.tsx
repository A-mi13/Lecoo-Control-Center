import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { FanIcon } from '@/components/icons';
import { ErrorLine, Page } from '@/components/Page';
import { Segment } from '@/components/Segment';
import { useAdoptSettings, useDaemonSettings } from '@/hooks/useDaemonSettings';
import { useTemperature } from '@/hooks/useTemperature';
import { useBoostStore } from '@/stores/boost';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { useTelemetryStore } from '@/stores/telemetry';
import { BoostCard } from './fans/BoostCard';

type FanArg = 'Cpu' | 'Gpu';
/** Turbo and Custom can only be set outside this app, but have to be shown as what they are. */
type DaemonFanMode = 'Auto' | 'Full' | 'Turbo' | 'Custom';

/** Reached on boost by an N155A. Other boards haven't been measured, they get no bar. */
const MAX_RPM: Record<string, number> = { N155A: 6600 };

function isMode(v: string): v is DaemonFanMode {
  return v === 'Auto' || v === 'Full' || v === 'Turbo' || v === 'Custom';
}

export default function Fans() {
  const { t } = useTranslation();
  const latest = useTelemetryStore((s) => s.latest);
  const caps = useCapabilitiesStore((s) => s.caps);
  const { settings, refresh } = useDaemonSettings();

  // Until capabilities arrive we assume both fans.
  const has = (index: string) => (caps ? caps.fans.some((f) => f.index === index) : true);
  const noFans = caps != null && caps.fans.length === 0;
  const maxRpm = caps ? MAX_RPM[caps.board] : undefined;

  const [modes, setModes] = useState<Record<FanArg, DaemonFanMode | null>>({
    Cpu: null,
    Gpu: null,
  });
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<{ fan: FanArg; msg: string } | null>(null);

  useAdoptSettings(settings, busy, (s) =>
    setModes({
      Cpu: isMode(s.fanModeCpu) ? s.fanModeCpu : null,
      Gpu: isMode(s.fanModeGpu) ? s.fanModeGpu : null,
    }),
  );

  async function applyMode(fan: FanArg, mode: 'Auto' | 'Full') {
    setBusy(true);
    setErr(null);
    // Optimistic, but reverted below if the daemon rejects it.
    const prev = modes;
    setModes({ ...modes, [fan]: mode });
    try {
      await invoke('set_fan_mode', { fan, mode: { kind: mode.toLowerCase() } });
      // The daemon ends a running boost when a mode is picked
      useBoostStore.getState().set(null);
    } catch (e) {
      setErr({ fan, msg: String(e) });
      setModes(prev);
    } finally {
      setBusy(false);
      // Re-read the authoritative state either way.
      refresh();
    }
  }

  if (noFans) {
    return (
      <Page title={t('fans.title')}>
        <Card>
          <p className="text-mute">{t('fans.unsupported', { board: caps?.board ?? '' })}</p>
        </Card>
      </Page>
    );
  }

  const column = (fan: FanArg, temp: number | null, rpm: number | null) => (
    <FanColumn
      key={fan}
      title={t(fan === 'Cpu' ? 'overview.cpu_fan' : 'overview.gpu_fan')}
      temp={temp}
      rpm={rpm}
      maxRpm={maxRpm}
      mode={modes[fan]}
      busy={busy}
      onMode={(m) => applyMode(fan, m)}
      err={err?.fan === fan ? err.msg : null}
    />
  );

  return (
    <Page title={t('fans.title')}>
      <div className="grid grid-cols-2 gap-4">
        {has('cpu') ? column('Cpu', latest?.cpuTempC ?? null, latest?.cpuFanRpm ?? null) : null}
        {has('gpu') ? column('Gpu', latest?.sysTempC ?? null, latest?.gpuFanRpm ?? null) : null}
      </div>
      <BoostCard />
    </Page>
  );
}

interface ColumnProps {
  title: string;
  temp: number | null;
  rpm: number | null;
  maxRpm: number | undefined;
  /** null until the daemon's current mode has been read. */
  mode: DaemonFanMode | null;
  busy: boolean;
  onMode: (m: 'Auto' | 'Full') => void;
  err: string | null;
}

function FanColumn({ title, temp, rpm, maxRpm, mode, busy, onMode, err }: ColumnProps) {
  const { t } = useTranslation();
  const { convert, label } = useTemperature();
  const boosting = useBoostStore((s) => s.until != null);
  const load = rpm != null && maxRpm ? Math.min(100, Math.round((rpm / maxRpm) * 100)) : null;

  return (
    <Card title={title}>
      <div className="flex items-center gap-4">
        {/* One turn when something changes. Spinning for real would be 40 turns
            a second, a blur on any screen, and it would never let the GPU rest. */}
        <FanIcon
          key={`${mode}-${boosting}`}
          className={'w-10 h-10 shrink-0 text-accent ' + (mode ? 'lc-turn' : '')}
        />
        <div className="font-display text-[28px] leading-9 font-semibold text-strong">
          {rpm ?? '—'}
          <span className="text-sm text-mute font-normal ml-1.5">{t('common.rpm')}</span>
        </div>
        <div className="ml-auto text-sm font-semibold text-strong">
          {temp != null ? `${convert(temp)} ${label}` : '—'}
        </div>
      </div>

      {load != null ? (
        <div className="flex items-center gap-3 mt-3">
          <div className="flex-1 h-1.5 rounded-full bg-line overflow-hidden">
            <div className="lc-fill h-full rounded-full bg-accent" style={{ width: `${load}%` }} />
          </div>
          <span className="text-xs text-mute w-9 text-right">{load}%</span>
        </div>
      ) : null}

      <div className="mt-4">
        <Segment
          label={title}
          options={[
            { label: t('fans.mode.auto'), value: 'Auto' },
            { label: t('fans.mode.full'), value: 'Full' },
          ]}
          value={mode}
          onChange={(m) => onMode(m === 'Full' ? 'Full' : 'Auto')}
          busy={busy}
        />
        <p className="text-sm text-mute mt-2">
          {mode ? t(`fans.description.${mode.toLowerCase()}`) : t('common.reading_state')}
        </p>
      </div>
      <ErrorLine>{err}</ErrorLine>
    </Card>
  );
}
