import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';

export interface UpdateCheck {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string;
  releaseName: string | null;
  releaseNotes: string | null;
  prerelease: boolean;
}

interface UpdatesState {
  result: UpdateCheck | null;
  busy: boolean;
  error: string | null;
  /** Shared by the Settings button and the automatic check. */
  check: () => Promise<void>;
}

export const useUpdatesStore = create<UpdatesState>((set, get) => ({
  result: null,
  busy: false,
  error: null,
  check: async () => {
    if (get().busy) return;
    set({ busy: true, error: null });
    try {
      set({ result: await invoke<UpdateCheck>('check_for_updates') });
    } catch (e) {
      set({ error: String(e) });
    } finally {
      set({ busy: false });
    }
  },
}));
