/**
 * PWM duty to the opacity of a light on the screen. Close to linear, so that
 * every move of a slider can be seen, but a LED at 1% is lit and has to look so.
 */
export function visible(duty: number): number {
  if (duty <= 0) return 0;
  return 0.12 + 0.88 * Math.pow(Math.min(1, duty), 0.85);
}
