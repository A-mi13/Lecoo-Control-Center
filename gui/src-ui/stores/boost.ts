import { create } from 'zustand';

interface BoostState {
  /** Epoch ms when the running fan boost ends, null when there is none. */
  until: number | null;
  set: (until: number | null) => void;
  /** Follows the daemon, which owns the real timer. */
  sync: (secondsLeft: number | null) => void;
}

/** The daemon reports whole seconds, don't let the countdown twitch by one. */
const JITTER_MS = 1500;

export const useBoostStore = create<BoostState>((set, get) => ({
  until: null,
  set: (until) => set({ until }),
  sync: (secondsLeft) => {
    const until = secondsLeft == null ? null : Date.now() + secondsLeft * 1000;
    const known = get().until;
    if (until != null && known != null && Math.abs(until - known) < JITTER_MS) return;
    if (until !== known) set({ until });
  },
}));
