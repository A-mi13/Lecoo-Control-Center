import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { Segment } from '@/components/Segment';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { useDaemonSettings } from '@/hooks/useDaemonSettings';

type Profile = 'Silent' | 'Default' | 'Performance';

const ALL_PROFILES: Profile[] = ['Silent', 'Default', 'Performance'];

function isProfile(v: string): v is Profile {
  return (ALL_PROFILES as string[]).includes(v);
}

export default function Power() {
  const { t } = useTranslation();
  const caps = useCapabilitiesStore((s) => s.caps);
  const { settings, refresh } = useDaemonSettings();
  const [current, setCurrent] = useState<Profile | null>(null);
  const [appliedAt, setAppliedAt] = useState<string>('—');
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const adopted = useRef<typeof settings>(null);

  // Adopt the daemon's profile, but only when a *new* snapshot arrives. The
  // effect also re-runs when `busy` flips back to false; without the ref
  // guard it would re-adopt the snapshot fetched before the apply and snap
  // the selection back to the old profile. A snapshot that lands mid-apply
  // is skipped too (it may predate the apply) — the refresh() issued after
  // the apply brings the authoritative state.
  useEffect(() => {
    if (!settings || settings === adopted.current) return;
    adopted.current = settings;
    if (busy) return;
    if (isProfile(settings.powerProfile)) setCurrent(settings.powerProfile);
  }, [settings, busy]);

  async function apply(p: Profile) {
    if (busy || p === current) return;
    setBusy(true);
    setErr(null);
    try {
      await invoke('set_power_profile', { profile: p });
      setCurrent(p);
      setAppliedAt(new Date().toLocaleTimeString());
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
      // Re-read the authoritative state either way (same pattern as Fans):
      // the daemon updates its in-memory settings before replying, so this
      // fetch reflects the apply and re-converges the hook's cache.
      refresh();
    }
  }

  // Only offer profiles this board accepts. The daemon reports them by name;
  // an empty list means the board has no power-profile register at all.
  const supported: Profile[] = caps
    ? ALL_PROFILES.filter((p) => caps.powerProfiles.includes(p))
    : ALL_PROFILES;
  const noProfiles = caps != null && caps.powerProfiles.length === 0;

  const options = supported.map((p) => ({
    label: t(`overview.profile.${p.toLowerCase()}`, p),
    value: p,
  }));

  return (
    <div className="flex flex-col gap-5">
      <header>
        <h1 className="text-2xl font-semibold text-text-strong tracking-tight">
          {t('power.title')}
        </h1>
        <p className="text-xs text-mute font-mono mt-0.5">{t('power.subtitle')}</p>
      </header>

      <Card title={t('power.profile_label')}>
        {noProfiles ? (
          <p className="text-xs text-mute font-mono">
            {t('power.unsupported', { board: caps?.board ?? '' })}
          </p>
        ) : (
          <>
            <Segment
              options={options}
              value={current}
              onChange={apply}
              disabled={busy}
            />
            <p className="text-sm text-text mt-4">
              {current
                ? t(`power.description.${current.toLowerCase()}`)
                : t('common.reading_state')}
            </p>
            {err ? <p className="text-xs text-warn font-mono mt-2">{err}</p> : null}
          </>
        )}
      </Card>

      {/* The EC register value used to be shown here, but the mapping now
          lives in per-board profiles in the daemon, so the GUI can't state it
          without guessing. Report the detected board instead. */}
      <Card title={t('power.diagnostics')}>
        <div className="flex justify-between text-sm py-2 border-b border-border">
          <span className="text-mute font-mono text-xs">{t('power.board')}</span>
          <span className="text-text-strong font-mono">{caps?.board ?? '—'}</span>
        </div>
        <div className="flex justify-between text-sm py-2">
          <span className="text-mute font-mono text-xs">{t('power.applied_at')}</span>
          <span className="text-text-strong font-mono">{appliedAt}</span>
        </div>
      </Card>
    </div>
  );
}
