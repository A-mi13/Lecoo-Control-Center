import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Card } from '@/components/Card';
import { ChoiceCard } from '@/components/ChoiceCard';
import { BoltIcon, GaugeIcon, MoonIcon } from '@/components/icons';
import { ErrorLine, Page } from '@/components/Page';
import { usePowerProfile, type Profile } from '@/hooks/usePowerProfile';
import { useCapabilitiesStore } from '@/stores/capabilities';
import { SourceProfilesCard } from './power/SourceProfilesCard';

const ICONS: Record<Profile, ReactNode> = {
  Silent: <MoonIcon className="w-7 h-7 mb-3 text-accent" />,
  Default: <GaugeIcon className="w-7 h-7 mb-3 text-accent" />,
  Performance: <BoltIcon className="w-7 h-7 mb-3 text-accent" />,
};

export default function Power() {
  const { t } = useTranslation();
  const caps = useCapabilitiesStore((s) => s.caps);
  const { profiles, current, apply, busy, err, settings, refresh } = usePowerProfile();

  return (
    <Page title={t('power.title')}>
      {profiles.length === 0 ? (
        <Card>
          <p className="text-mute">{t('power.unsupported', { board: caps?.board ?? '' })}</p>
        </Card>
      ) : (
        <>
          <div>
            <div
              role="radiogroup"
              aria-label={t('power.title')}
              aria-busy={busy || undefined}
              className="grid grid-cols-3 gap-4"
            >
              {profiles.map((p) => (
                <ChoiceCard
                  key={p}
                  selected={current === p}
                  onSelect={() => apply(p)}
                  icon={ICONS[p]}
                  title={t(`power.profile.${p.toLowerCase()}`)}
                  note={t(`power.description.${p.toLowerCase()}`)}
                />
              ))}
            </div>
            <ErrorLine>{err}</ErrorLine>
          </div>
          <SourceProfilesCard profiles={profiles} settings={settings} refresh={refresh} />
        </>
      )}
    </Page>
  );
}
