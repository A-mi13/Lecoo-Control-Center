import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Card } from '@/components/Card';
import { useBoostStore } from '@/stores/boost';

const MINUTES = [1, 3];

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
    const timer = setInterval(tick, 500);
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
  const button =
    'px-3 py-1.5 text-[11px] font-mono uppercase tracking-wide rounded-md border border-border text-text hover:border-accent hover:text-accent transition disabled:opacity-50';

  return (
    <Card title={t('fans.boost.title')}>
      <p className="text-sm text-text">{t('fans.boost.body')}</p>
      <div className="flex items-center gap-2 mt-3">
        {until != null ? (
          <>
            <span className="text-2xl font-mono tabular-nums text-accent mr-2" role="timer">
              {clock(left)}
            </span>
            <button type="button" onClick={() => boost(0)} disabled={busy} className={button}>
              {t('fans.boost.stop')}
            </button>
          </>
        ) : (
          MINUTES.map((m) => (
            <button
              key={m}
              type="button"
              onClick={() => boost(m * 60)}
              disabled={busy}
              className={button}
            >
              {t('fans.boost.minutes', { m })}
            </button>
          ))
        )}
      </div>
      {err ? <p className="text-xs text-warn font-mono mt-2">{err}</p> : null}
    </Card>
  );
}
