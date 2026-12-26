import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { useTelemetryStore } from '@/stores/telemetry';
import { useCapabilitiesStore, type ChargePreset } from '@/stores/capabilities';
import { CustomRange } from './battery/CustomRange';
import { GaugeCard } from './battery/GaugeCard';

type ApplyOutcome =
  | { kind: 'applied' }
  | { kind: 'pending'; reason: string };

/** Percent label for a preset: an explicit range, or 100% for Full. */
function pctLabel(p: ChargePreset): string {
  if (p.range) return `${p.range[0]}–${p.range[1]}%`;
  return p.key === 'full' ? '100%' : '';
}

/** Same key format as intent_key() in gui/src/ipc_client.rs. */
export function rangeFromKey(key: string | null): [number, number] | null {
  const m = key?.match(/^preserve:(\d+)-(\d+)$/);
  return m ? [Number(m[1]), Number(m[2])] : null;
}

export default function Battery() {
  const { t } = useTranslation();
  const latest = useTelemetryStore((s) => s.latest);
  const caps = useCapabilitiesStore((s) => s.caps);

  // Optimistic selection, held only while an apply is in flight. Once the
  // daemon reports back we defer to its value entirely.
  const [inFlight, setInFlight] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const presets = caps?.chargePresets ?? [];
  const reported = latest?.charge.desired ?? null;
  // Telemetry lags by up to one poll interval (3–10 s), so dropping `inFlight`
  // the moment the request returns would show the *old* preset until the next
  // sample lands. Keep the applied key until telemetry catches up with it.
  const current = inFlight ?? reported;
  const pending = latest?.charge.pending ?? null;

  useEffect(() => {
    if (inFlight && reported === inFlight) setInFlight(null);
  }, [reported, inFlight]);

  // Clear a stale precondition note once the daemon reports it resolved.
  useEffect(() => {
    if (!pending) setNote(null);
  }, [pending]);

  const bounds = caps?.chargeCustomRange ?? null;
  const customActive = presets.some((p) => p.key === current) ? null : rangeFromKey(current);

  async function apply(key: string, command: string, args: Record<string, unknown>) {
    if (busy || key === current) return;
    setBusy(true);
    setInFlight(key);
    setErr(null);
    setNote(null);
    try {
      const outcome = await invoke<ApplyOutcome>(command, args);
      if (outcome.kind === 'pending') setNote(outcome.reason);
    } catch (e) {
      setErr(String(e));
      setInFlight(null);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex flex-col gap-5">
      <header className="flex items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold text-text-strong tracking-tight">
            {t('battery.title')}
          </h1>
          <p className="text-xs text-mute font-mono mt-0.5">{t('battery.subtitle')}</p>
        </div>
        {latest ? (
          <div className="text-right">
            <div className="text-2xl font-mono tabular-nums text-text-strong">
              {latest.batteryPercent}
              <span className="text-sm text-mute ml-0.5">%</span>
            </div>
            <div className="text-[10px] font-mono text-mute uppercase tracking-widest">
              {t(
                latest.acConnected === true
                  ? 'overview.battery.plugged'
                  : latest.acConnected === false
                    ? 'overview.battery.on_battery'
                    : 'overview.battery.unknown',
              )}
            </div>
          </div>
        ) : null}
      </header>

      {latest?.battery ? (
        <GaugeCard
          gauge={latest.battery}
          soc={latest.batteryPercent}
          acConnected={latest.acConnected}
          limitMin={latest.charge.limitMin}
          limitMax={latest.charge.limitMax}
        />
      ) : null}

      <Card title={t('battery.limit_label')}>
        {caps && !caps.chargeSupported ? (
          <p className="text-xs text-mute font-mono">
            {t('battery.unsupported', { board: caps.board })}
          </p>
        ) : presets.length === 0 ? (
          <p className="text-xs text-mute font-mono">{t('battery.waiting')}</p>
        ) : (
          <div className="flex flex-col gap-1.5">
            {presets.map((preset) => {
              const active = current === preset.key;
              const label = pctLabel(preset);
              return (
                <button
                  key={preset.key}
                  type="button"
                  onClick={() => apply(preset.key, 'set_charge_intent', { key: preset.key })}
                  disabled={busy}
                  className={
                    'flex justify-between items-center px-3 py-2.5 rounded-md border text-sm transition disabled:opacity-50 ' +
                    (active
                      ? 'bg-accent-bg border-accent text-accent'
                      : 'bg-bg border-border text-text hover:border-mute')
                  }
                >
                  <div className="flex flex-col items-start text-left">
                    <span className="font-mono text-xs">
                      {t(`battery.preset.${preset.name}`, {
                        defaultValue: preset.name,
                      })}
                    </span>
                    <span className="text-[10px] text-mute font-sans mt-0.5">
                      {t(`battery.preset_desc.${preset.name}`, { defaultValue: '' })}
                    </span>
                  </div>
                  {label ? (
                    <span className="font-mono text-xs shrink-0 ml-2">{label}</span>
                  ) : null}
                </button>
              );
            })}
            {bounds ? (
              <CustomRange
                bounds={bounds}
                active={customActive}
                busy={busy}
                onApply={(min, max) =>
                  apply(`preserve:${min}-${max}`, 'set_charge_range', { min, max })
                }
              />
            ) : null}
          </div>
        )}

        {/* The daemon's own explanation for a not-yet-applied intent. Shown
            verbatim — it knows the precondition, the GUI doesn't. */}
        {(note ?? pending) ? (
          <p className="text-xs text-mute font-mono mt-3">{note ?? pending}</p>
        ) : null}
        {err ? <p className="text-xs text-warn font-mono mt-3">{err}</p> : null}
      </Card>
    </div>
  );
}
