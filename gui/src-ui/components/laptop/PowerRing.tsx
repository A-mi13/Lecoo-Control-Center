import { useEffect, useRef } from 'react';
import {
  BRIGHTNESS_PCT,
  DELAY_MS,
  STEP_SECONDS,
  type BreathConfig,
} from '@/pages/led/presets';
import { visible } from './light';

/** Long enough to see the rhythm, then the page is quiet again. */
const PLAY_MS = 7000;
/** No more than three flashes a second, whatever the preset does. */
const MIN_CYCLE_MS = 340;

/** One breath as Web Animations keyframes. Steps, because each one costs a frame. */
export function breathKeyframes(c: BreathConfig): { frames: Keyframe[]; duration: number } {
  const up = STEP_SECONDS[c.step_up] * 1000;
  const top = DELAY_MS[c.delay_at_max];
  const down = STEP_SECONDS[c.step_down] * 1000;
  const rest = DELAY_MS[c.delay_at_min];
  const cycle = up + top + down + rest;
  const peak = visible(BRIGHTNESS_PCT[c.max_brightness]);
  return {
    duration: Math.max(MIN_CYCLE_MS, cycle),
    frames: [
      { opacity: 0, offset: 0, easing: 'steps(12)' },
      { opacity: peak, offset: up / cycle },
      { opacity: peak, offset: (up + top) / cycle, easing: 'steps(12)' },
      { opacity: 0, offset: (up + top + down) / cycle },
      { opacity: 0, offset: 1 },
    ],
  };
}

interface Props {
  /** Steady brightness, 0..1. Also what an effect settles on. */
  duty: number;
  /** Plays for a few seconds whenever it changes. */
  effect?: BreathConfig | null;
  /** Change it to play the effect again. */
  replay?: number;
  label: string;
}

/** The power button with its ring, between F6 and F7 as on the real thing. */
export function PowerRing({ duty, effect, replay, label }: Props) {
  const glow = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const el = glow.current;
    if (!el || !effect) return;
    if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return;
    const { frames, duration } = breathKeyframes(effect);
    // Runs on the compositor, React isn't involved, and it ends by itself
    const animation = el.animate?.(frames, {
      duration,
      iterations: Math.max(1, Math.round(PLAY_MS / duration)),
    });
    return () => animation?.cancel();
  }, [effect, replay]);

  return (
    <div
      role="img"
      aria-label={label}
      className="relative h-full min-h-44 rounded-md overflow-hidden bg-chassis flex items-center justify-center"
    >
      <div className="absolute w-24 h-24 -translate-y-4 rounded-full border-[5px] border-glow/20" />
      <div
        ref={glow}
        className="absolute w-24 h-24 -translate-y-4 rounded-full border-[5px] border-glow"
        style={{
          opacity: visible(duty),
          boxShadow:
            '0 0 28px 4px rgba(234,242,255,.55), inset 0 0 18px 2px rgba(234,242,255,.35)',
        }}
      />
      <div
        aria-hidden
        className="absolute -bottom-3 inset-x-0 flex justify-center gap-2 text-xs font-semibold text-[#8b8f98]"
      >
        {['F4', 'F5', 'F6', 'F7', 'F8', 'F9'].map((k) => (
          <span key={k} className="w-20 h-10 shrink-0 rounded bg-key pt-2 pl-2.5">
            {k}
          </span>
        ))}
      </div>
    </div>
  );
}
