import { create } from 'zustand';

export interface ChargeState {
  /** Intent key matching one of `Capabilities.chargePresets[].key`. */
  desired: string;
  /** What the EC is actually honouring right now. */
  effective: string;
  /** Thresholds in force; (0, 0) means no limit. */
  limitMin: number;
  limitMax: number;
  /** Daemon's reason why `desired` isn't in force yet. Display as-is. */
  pending: string | null;
}

/** Battery gauge readings. Mirrors BatteryView in gui/src/state.rs. */
export interface BatteryGauge {
  healthPct: number | null;
  cycles: number;
  designMah: number;
  fullMah: number;
  remainingMah: number;
  fullWh: number;
  remainingWh: number;
  voltageMv: number;
  cellMv: number | null;
  /** Negative while discharging, 0 when idle. */
  currentMa: number;
  powerW: number;
  /** Until empty, or until the charge limit while charging. */
  etaMin: number | null;
}

export interface TelemetrySample {
  cpuTempC: number;
  sysTempC: number;
  cpuFanRpm: number;
  gpuFanRpm: number;
  batteryPercent: number;
  /** null on boards without a gauge. */
  battery: BatteryGauge | null;
  charge: ChargeState;
  /** null when Windows couldn't tell us — fall back to "unknown". */
  acConnected: boolean | null;
  /** Seconds until the daemon ends a running fan boost, null without one. */
  fanBoostLeftS: number | null;
  timestampMs: number;
}

/** Extremes since the app was started. */
export interface TempRange {
  min: number;
  max: number;
}

const widen = (r: TempRange | null, v: number): TempRange =>
  r ? { min: Math.min(r.min, v), max: Math.max(r.max, v) } : { min: v, max: v };

interface TelemetryState {
  cpuRange: TempRange | null;
  sysRange: TempRange | null;
  latest: TelemetrySample | null;
  history: TelemetrySample[];
  maxHistory: number;
  push: (s: TelemetrySample) => void;
  setMaxHistory: (n: number) => void;
}

// Replaced by useStartupSync once the real window and poll interval are known.
const DEFAULT_MAX_HISTORY = 1800;

export const useTelemetryStore = create<TelemetryState>((set) => ({
  cpuRange: null,
  sysRange: null,
  latest: null,
  history: [],
  maxHistory: DEFAULT_MAX_HISTORY,
  push: (s) =>
    set((state) => {
      const next = state.history.length >= state.maxHistory
        ? [...state.history.slice(state.history.length - state.maxHistory + 1), s]
        : [...state.history, s];
      return {
        latest: s,
        history: next,
        cpuRange: widen(state.cpuRange, s.cpuTempC),
        sysRange: widen(state.sysRange, s.sysTempC),
      };
    }),
  setMaxHistory: (n) => set({ maxHistory: Math.max(60, n) }),
}));
