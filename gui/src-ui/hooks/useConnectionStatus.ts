import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** Mirrors ConnectionStatus in gui/src/state.rs. */
export type ConnectionStatus =
  | { kind: 'disconnected' }
  | { kind: 'connecting' }
  /** Empty version: connected, but capability discovery failed. */
  | { kind: 'connected'; daemonVersion: string }
  | { kind: 'unsupported'; board: string; chip: string | null }
  | { kind: 'error'; message: string };

export function useConnectionStatus(): ConnectionStatus {
  const [status, setStatus] = useState<ConnectionStatus>({ kind: 'disconnected' });

  useEffect(() => {
    invoke<ConnectionStatus | null>('get_connection_status')
      .then((s) => {
        if (s) setStatus(s);
      })
      .catch(() => {});
    const p = listen<ConnectionStatus>('connection-status', (e) => setStatus(e.payload));
    return () => {
      p.then((fn) => fn()).catch(() => {});
    };
  }, []);

  return status;
}
