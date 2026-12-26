/**
 * Narrower than this and the charger would switch on and off all the time.
 * Also the tightest gap among the daemon's own presets.
 */
export const MIN_GAP = 5;

/** Moves the other end along instead of letting the two cross. */
export function clampRange(
  [min, max]: [number, number],
  moved: 'min' | 'max',
  [lo, hi]: [number, number],
): [number, number] {
  if (moved === 'min') {
    const m = Math.min(Math.max(min, lo), hi - MIN_GAP);
    return [m, Math.max(max, m + MIN_GAP)];
  }
  const m = Math.max(Math.min(max, hi), lo + MIN_GAP);
  return [Math.min(min, m - MIN_GAP), m];
}

/** Same key format as intent_key() in gui/src/ipc_client.rs. */
export function rangeFromKey(key: string | null): [number, number] | null {
  const m = key?.match(/^preserve:(\d+)-(\d+)$/);
  return m ? [Number(m[1]), Number(m[2])] : null;
}
