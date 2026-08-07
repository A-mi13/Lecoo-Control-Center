import { useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCapabilitiesStore, type Capabilities } from '@/stores/capabilities';

/**
 * Keeps the capability store in sync with the daemon. The backend fetches
 * capabilities once per connection and emits them, so this only needs to seed
 * the initial value and follow subsequent reconnects.
 */
export function useCapabilitiesSubscription() {
  const set = useCapabilitiesStore((s) => s.set);

  useEffect(() => {
    let cancelled = false;

    invoke<Capabilities | null>('get_capabilities')
      .then((initial) => {
        if (!cancelled) set(initial);
      })
      .catch(() => {});

    const unlistenPromise = listen<Capabilities>('capabilities', (e) => {
      set(e.payload);
    });

    return () => {
      cancelled = true;
      unlistenPromise.then((fn) => fn()).catch(() => {});
    };
  }, [set]);
}
