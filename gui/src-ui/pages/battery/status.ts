import type { StripTone } from '@/components/ChargeStrip';
import type { BatteryGauge, TelemetrySample } from '@/stores/telemetry';

export interface StatusInput {
  /** Negative while discharging. null when the board has no gauge. */
  currentMa: number | null;
  /** Charge level as the EC reports it, 0..=100. */
  soc: number;
  acConnected: boolean | null;
  /** (0, 0) means no limit. */
  limitMin: number;
  limitMax: number;
}

export type BatteryStatus = 'charging' | 'discharging' | 'held' | 'full' | 'idle';

const LOW_SOC = 20;

export function limitOf(s: Pick<StatusInput, 'limitMin' | 'limitMax'>): [number, number] | null {
  return s.limitMax > 0 && s.limitMax < 100 && s.limitMin < s.limitMax
    ? [s.limitMin, s.limitMax]
    : null;
}

export function statusInput(s: TelemetrySample): StatusInput {
  return {
    currentMa: s.battery?.currentMa ?? null,
    soc: s.batteryPercent,
    acConnected: s.acConnected,
    limitMin: s.charge.limitMin,
    limitMax: s.charge.limitMax,
  };
}

export function batteryStatus(s: StatusInput): BatteryStatus {
  if (s.currentMa != null && s.currentMa !== 0) {
    return s.currentMa > 0 ? 'charging' : 'discharging';
  }
  if (s.acConnected !== true) {
    return s.acConnected === false && s.currentMa == null ? 'discharging' : 'idle';
  }
  const limit = limitOf(s);
  // Between the two values the charger waits for the lower one, so that's
  // holding as well. Below it, not charging has some other reason.
  if (limit && s.soc >= (s.currentMa == null ? limit[1] : limit[0])) return 'held';
  if (s.soc >= 99) return 'full';
  return s.currentMa == null ? 'charging' : 'idle';
}

export function stripTone(status: BatteryStatus, soc: number): StripTone {
  if (status === 'charging') return 'ok';
  return status === 'discharging' && soc <= LOW_SOC ? 'warn' : 'accent';
}

/** A trickle gives estimates of several days, which tell nobody anything. */
const MAX_ETA_MIN = 48 * 60;

export function usefulEta(min: number | null): { h: number; m: number } | null {
  if (min == null || min < 1 || min > MAX_ETA_MIN) return null;
  return { h: Math.floor(min / 60), m: min % 60 };
}

/**
 * False when the "learned" full capacity is exactly the factory figure. A
 * measurement would not land on it: the firmware repeats its constant and
 * derives the charge left from it too (an N155A says 5200 of 5200 mAh after 167
 * cycles). Health, capacity and energy are made up then, and must not be shown.
 */
export function capacityIsMeasured(g: BatteryGauge): boolean {
  return g.fullMah > 0 && g.designMah > 0 && g.fullMah !== g.designMah;
}
