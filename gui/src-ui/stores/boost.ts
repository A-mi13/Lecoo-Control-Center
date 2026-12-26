import { create } from 'zustand';

interface BoostState {
  /** Epoch ms when the running fan boost ends, null when there is none. */
  until: number | null;
  set: (until: number | null) => void;
}

/**
 * Only for the countdown, which has to survive leaving the Fans page. The timer
 * that matters runs in the daemon.
 */
export const useBoostStore = create<BoostState>((set) => ({
  until: null,
  set: (until) => set({ until }),
}));
