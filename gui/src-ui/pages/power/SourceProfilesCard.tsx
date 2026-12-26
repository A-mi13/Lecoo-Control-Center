import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { ErrorLine } from '@/components/Page';
import { Segment } from '@/components/Segment';
import { useAdoptSettings, type DaemonSettings } from '@/hooks/useDaemonSettings';

/** Segment can't hold null, and null already means "not known yet" there. */
const KEEP = 'keep';

interface Props {
  profiles: string[];
  settings: DaemonSettings | null;
  refresh: () => void;
}

/** Switches the profile when the charger is plugged in or pulled out. */
export function SourceProfilesCard({ profiles, settings, refresh }: Props) {
  const { t } = useTranslation();
  const [rule, setRule] = useState<{ ac: string; battery: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useAdoptSettings(settings, busy, (s) =>
    setRule({ ac: s.profileOnAc ?? KEEP, battery: s.profileOnBattery ?? KEEP }),
  );

  async function apply(source: 'ac' | 'battery', profile: string) {
    // Both go in one command: without the other one's value we'd erase it
    if (!rule) return;
    const next = { ...rule, [source]: profile };
    setRule(next);
    setBusy(true);
    setErr(null);
    const value = (p: string) => (p === KEEP ? null : p);
    try {
      await invoke('set_source_profiles', { ac: value(next.ac), battery: value(next.battery) });
    } catch (e) {
      setErr(String(e));
      setRule(rule);
    } finally {
      setBusy(false);
      refresh();
    }
  }

  const options = [
    { value: KEEP, label: t('power.source.keep') },
    ...profiles.map((p) => ({ value: p, label: t(`power.profile.${p.toLowerCase()}`) })),
  ];

  return (
    <Card title={t('power.source.title')}>
      {(['ac', 'battery'] as const).map((source) => (
        <div key={source} className="flex items-center justify-between gap-3 py-1.5">
          <span className="text-sm text-text">{t(`power.source.${source}`)}</span>
          <Segment
            label={t(`power.source.${source}`)}
            options={options}
            value={rule?.[source] ?? null}
            onChange={(p) => apply(source, p)}
            busy={busy || !rule}
          />
        </div>
      ))}
      <p className="text-sm text-mute mt-2">{t('power.source.body')}</p>
      <ErrorLine>{err}</ErrorLine>
    </Card>
  );
}
