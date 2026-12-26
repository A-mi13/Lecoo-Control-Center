import { useEffect, useState } from 'react';
import { useSettingsStore } from '@/stores/settings';
import type { TelemetrySample } from '@/stores/telemetry';

/** True once three samples in a row have failed to arrive. */
export function useStale(latest: TelemetrySample | null): boolean {
  const pollIntervalSec = useSettingsStore((s) => s.pollIntervalSec);
  const [stale, setStale] = useState(false);

  useEffect(() => {
    setStale(false);
    const timer = setTimeout(() => setStale(true), pollIntervalSec * 3000 + 2000);
    return () => clearTimeout(timer);
  }, [latest, pollIntervalSec]);

  return stale;
}
