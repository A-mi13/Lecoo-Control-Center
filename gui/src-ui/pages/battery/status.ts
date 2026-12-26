import type { BatteryGauge } from '@/stores/telemetry';

export interface StatusInput {
  gauge: BatteryGauge;
  /** Charge level as the EC reports it, 0..=100. */
  soc: number;
  acConnected: boolean | null;
  /** (0, 0) means no limit. */
  limitMin: number;
  limitMax: number;
}

export type BatteryStatus =
  | { kind: 'charging'; toLimit: boolean }
  | { kind: 'discharging' }
  /** On AC and not charging because the limit says so. */
  | { kind: 'held' }
  | { kind: 'full' }
  | { kind: 'idle' };

export function hasLimit(min: number, max: number): boolean {
  return max > 0 && max < 100 && min < max;
}

export function batteryStatus(s: StatusInput): BatteryStatus {
  const limited = hasLimit(s.limitMin, s.limitMax);
  if (s.gauge.currentMa > 0) return { kind: 'charging', toLimit: limited };
  if (s.gauge.currentMa < 0) return { kind: 'discharging' };
  if (s.acConnected !== true) return { kind: 'idle' };
  // Between the two values the charger waits for the lower one, so that's
  // holding as well. Below it, not charging has some other reason.
  if (limited && s.soc >= s.limitMin) return { kind: 'held' };
  if (s.soc >= 99) return { kind: 'full' };
  return { kind: 'idle' };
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
