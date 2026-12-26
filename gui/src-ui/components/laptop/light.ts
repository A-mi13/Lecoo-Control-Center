/**
 * PWM duty to something a screen can show. A LED at 8% duty is clearly lit, 8%
 * opacity is not: the eye works on a curve.
 */
export function visible(duty: number): number {
  if (duty <= 0) return 0;
  return Math.min(1, Math.pow(Math.min(1, duty), 0.45));
}
