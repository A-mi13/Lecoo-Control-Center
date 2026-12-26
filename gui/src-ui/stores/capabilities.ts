import { create } from 'zustand';

export interface FanCap {
  /** "cpu" or "gpu". */
  index: string;
  /** Max safe PWM duty. camelCase: FanCapView is serialized with rename_all. */
  dutyMax: number;
}

export interface ChargePreset {
  /** Daemon-supplied preset name, used as the i18n lookup key. */
  name: string;
  /** Opaque intent key to hand back to `set_charge_intent`. */
  key: string;
  /** Threshold range, when the preset pins one. */
  range: [number, number] | null;
}

/**
 * What the connected board actually supports, as reported by the daemon.
 * Null while disconnected or when discovery failed — in that case the UI
 * shows controls ungated, matching the pre-capability behaviour.
 */
export interface Capabilities {
  board: string;
  daemonVersion: string;
  fans: FanCap[];
  sensors: string[];
  powerProfiles: string[];
  kbdOnOff: boolean;
  kbdLevels: boolean;
  kbdCustom: boolean;
  ledOnOff: boolean;
  ledBrightness: boolean;
  ledAnimation: boolean;
  batteryLeds: boolean;
  batteryInfo: boolean;
  chargeSupported: boolean;
  chargeCustomRange: [number, number] | null;
  chargePresets: ChargePreset[];
}

interface CapabilitiesState {
  caps: Capabilities | null;
  set: (c: Capabilities | null) => void;
}

export const useCapabilitiesStore = create<CapabilitiesState>((set) => ({
  caps: null,
  set: (c) => set({ caps: c }),
}));

/**
 * True when the board is known to lack a feature. Unknown capabilities (no
 * daemon yet) return false so nothing is hidden on a transient disconnect.
 */
export function lacks(
  caps: Capabilities | null,
  pick: (c: Capabilities) => boolean,
): boolean {
  return caps ? !pick(caps) : false;
}
