import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Button } from '@/components/Button';
import { Card } from '@/components/Card';
import { ErrorLine } from '@/components/Page';
import { useBoostStore } from '@/stores/boost';

const MINUTES = [1, 3];
/** What a full ring stands for, the longest boost there is. */
const FULL_SECONDS = 180;
const RADIUS = 30;
const LENGTH = 2 * Math.PI * RADIUS;

function clock(seconds: number): string {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

export function BoostCard() {
  const { t } = useTranslation();
  const until = useBoostStore((s) => s.until);
  const setUntil = useBoostStore((s) => s.set);
  const [now, setNow] = useState(() => Date.now());
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (until == null) return;
    const tick = () => {
      setNow(Date.now());
      if (Date.now() >= until) setUntil(null);
    };
    tick();
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  }, [until, setUntil]);

  async function boost(seconds: number) {
    setBusy(true);
    setErr(null);
    try {
      await invoke('boost_fans', { seconds });
      setUntil(seconds > 0 ? Date.now() + seconds * 1000 : null);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  }

  const left = until == null ? 0 : Math.max(0, Math.ceil((until - now) / 1000));

  return (
    <Card title={t('fans.boost.title')}>
      <div className="flex items-center gap-5">
        {until != null ? (
          <div className="relative w-[68px] h-[68px] shrink-0">
            <svg viewBox="0 0 68 68" aria-hidden className="w-full h-full -rotate-90">
              <circle
                cx={34}
                cy={34}
                r={RADIUS}
                fill="none"
                stroke="var(--color-line)"
                strokeWidth={5}
              />
              <circle
                cx={34}
                cy={34}
                r={RADIUS}
                fill="none"
                stroke="var(--color-accent)"
                strokeWidth={5}
                strokeLinecap="round"
                strokeDasharray={LENGTH}
                strokeDashoffset={LENGTH * (1 - Math.min(1, left / FULL_SECONDS))}
              />
            </svg>
            <span
              role="timer"
              className="absolute inset-0 flex items-center justify-center text-base font-semibold text-strong"
            >
              {clock(left)}
            </span>
          </div>
        ) : null}
        <p className="text-sm text-text max-w-[62ch]">{t('fans.boost.body')}</p>
        <div className="flex gap-2 ml-auto">
          {until != null ? (
            <Button onClick={() => boost(0)} disabled={busy}>
              {t('fans.boost.stop')}
            </Button>
          ) : (
            MINUTES.map((m) => (
              <Button key={m} onClick={() => boost(m * 60)} disabled={busy}>
                {t('common.minutes', { m })}
              </Button>
            ))
          )}
        </div>
      </div>
      <ErrorLine>{err}</ErrorLine>
    </Card>
  );
}
