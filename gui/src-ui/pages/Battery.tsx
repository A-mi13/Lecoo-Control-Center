import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Button } from '@/components/Button';
import { Card } from '@/components/Card';
import { ChoiceCard } from '@/components/ChoiceCard';
import { NumberField } from '@/components/NumberField';
import { ErrorLine, Page } from '@/components/Page';
import { useTelemetryStore } from '@/stores/telemetry';
import { useCapabilitiesStore, type ChargePreset } from '@/stores/capabilities';
import { clampRange, MIN_GAP, rangeFromKey } from './battery/range';
import { StatusCard } from './battery/StatusCard';

type ApplyOutcome =
  | { kind: 'applied' }
  | { kind: 'pending'; reason: string };

/** "70–80%" for a preset with a range, 100% for Full, nothing where the firmware decides. */
function percentOf(p: ChargePreset): string | null {
  if (p.range) return `${p.range[0]}–${p.range[1]}%`;
  return p.key === 'full' ? '100%' : null;
}

const upperEnd = (p: ChargePreset) => p.range?.[1] ?? (p.key === 'full' ? 100 : 0);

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
  // Set while the custom range is being edited, not applied yet
  const [draft, setDraft] = useState<[number, number] | null>(null);

  const presets = [...(caps?.chargePresets ?? [])].sort((a, b) => upperEnd(b) - upperEnd(a));
  const reported = latest?.charge.desired ?? null;
  // Telemetry may be a sample behind. Keep the applied key until it catches up.
  const current = inFlight ?? reported;
  const pending = latest?.charge.pending ?? null;

  const bounds = caps?.chargeCustomRange ?? null;
  const currentRange = rangeFromKey(current);
  const customActive = currentRange != null && !presets.some((p) => p.key === current);

  useEffect(() => {
    if (inFlight && reported === inFlight) setInFlight(null);
  }, [reported, inFlight]);

  // Clear a stale precondition note once the daemon reports it resolved.
  useEffect(() => {
    if (!pending) setNote(null);
  }, [pending]);

  async function apply(key: string, command: string, args: Record<string, unknown>) {
    if (busy) return;
    setDraft(null);
    if (key === current) return;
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

  function edit(end: 'min' | 'max', value: number) {
    if (!bounds) return;
    setDraft((d) => {
      const [min, max] = d ?? [70, 80];
      return clampRange(end === 'min' ? [value, max] : [min, value], end, bounds);
    });
  }

  const chosen = presets.find((p) => p.key === current);
  const hint = draft
    ? t('battery.custom.hint')
    : chosen
      ? t(`battery.preset_desc.${chosen.name}`, { defaultValue: '' })
      : customActive
        ? t('battery.custom.hint')
        : null;

  return (
    <Page title={t('battery.title')}>
      {latest ? <StatusCard sample={latest} draft={draft} onEdit={edit} /> : null}

      <Card title={t('battery.limit_label')}>
        {caps && !caps.chargeSupported ? (
          <p className="text-mute">{t('battery.unsupported', { board: caps.board })}</p>
        ) : presets.length === 0 ? (
          <p className="text-mute">{t('battery.waiting')}</p>
        ) : (
          <>
            <div
              role="radiogroup"
              aria-label={t('battery.limit_label')}
              aria-busy={busy || undefined}
              className="grid grid-cols-[repeat(auto-fit,minmax(100px,1fr))] gap-2"
            >
              {presets.map((p) => {
                const name = t(`battery.preset.${p.name}`, { defaultValue: p.name });
                const percent = percentOf(p);
                return (
                  <ChoiceCard
                    key={p.key}
                    selected={!draft && current === p.key}
                    onSelect={() => apply(p.key, 'set_charge_intent', { key: p.key })}
                    title={percent ?? name}
                    note={percent ? name : undefined}
                    className="px-3 py-2.5"
                  />
                );
              })}
              {bounds ? (
                <ChoiceCard
                  selected={draft != null || customActive}
                  onSelect={() => setDraft((d) => d ?? currentRange ?? [70, 80])}
                  title={
                    customActive && !draft
                      ? `${currentRange[0]}–${currentRange[1]}%`
                      : t('battery.custom.title')
                  }
                  note={customActive && !draft ? t('battery.custom.title') : t('battery.custom.note')}
                  className="px-3 py-2.5"
                />
              ) : null}
            </div>

            {hint ? <p className="text-sm text-mute mt-3">{hint}</p> : null}

            {draft && bounds ? (
              <div className="flex items-center gap-6 flex-wrap mt-3">
                <NumberField
                  label={t('battery.custom.from')}
                  value={draft[0]}
                  min={bounds[0]}
                  max={bounds[1] - MIN_GAP}
                  onChange={(v) => edit('min', v)}
                  unit="%"
                />
                <NumberField
                  label={t('battery.custom.to')}
                  value={draft[1]}
                  min={bounds[0] + MIN_GAP}
                  max={bounds[1]}
                  onChange={(v) => edit('max', v)}
                  unit="%"
                />
                <div className="flex gap-2 ml-auto">
                  <Button onClick={() => setDraft(null)}>{t('common.cancel')}</Button>
                  <Button
                    primary
                    disabled={busy}
                    onClick={() =>
                      apply(`preserve:${draft[0]}-${draft[1]}`, 'set_charge_range', {
                        min: draft[0],
                        max: draft[1],
                      })
                    }
                  >
                    {t('common.apply')}
                  </Button>
                </div>
              </div>
            ) : null}
          </>
        )}

        {/* The daemon's own explanation for a not-yet-applied intent. Shown
            verbatim — it knows the precondition, the GUI doesn't. */}
        {(note ?? pending) ? <p className="text-sm text-text mt-3">{note ?? pending}</p> : null}
        <ErrorLine>{err}</ErrorLine>
      </Card>
    </Page>
  );
}
