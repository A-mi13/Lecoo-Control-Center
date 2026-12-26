import { useTranslation } from 'react-i18next';
import { Segment } from '@/components/Segment';
import { useThemeStore, type ThemeMode } from '@/stores/theme';

const MODES: ThemeMode[] = ['light', 'dark', 'auto'];

export function ThemeToggle() {
  const { t } = useTranslation();
  const mode = useThemeStore((s) => s.mode);
  const setMode = useThemeStore((s) => s.setMode);
  return (
    <Segment
      label={t('settings.field.theme')}
      options={MODES.map((m) => ({ value: m, label: t(`theme.${m}`) }))}
      value={mode}
      onChange={setMode}
    />
  );
}
