import { useTranslation } from 'react-i18next';
import { useThemeStore, type ThemeMode } from '@/stores/theme';

const OPTIONS: ThemeMode[] = ['light', 'dark', 'auto'];

export function ThemeToggle() {
  const { t } = useTranslation();
  const mode = useThemeStore((s) => s.mode);
  const setMode = useThemeStore((s) => s.setMode);

  return (
    <div className="inline-flex gap-0.5 bg-bg-elev border border-border p-0.5 rounded-md">
      {OPTIONS.map((opt) => {
        const active = mode === opt;
        return (
          <button
            key={opt}
            type="button"
            onClick={() => setMode(opt)}
            className={
              'px-3 py-1 text-[11px] font-mono uppercase tracking-wide rounded ' +
              (active
                ? 'bg-accent text-white'
                : 'text-mute hover:text-text')
            }
          >
            {t(`theme.${opt}`)}
          </button>
        );
      })}
    </div>
  );
}
