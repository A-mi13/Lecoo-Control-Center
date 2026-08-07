// @vitest-environment jsdom
import { beforeEach, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';

// The daemon's view of the world: get_settings returns whatever profile the
// last set_power_profile stored, mirroring the real daemon (handlers.rs updates
// in-memory state before replying Success).
let daemonProfile = 'Default';

const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
  if (cmd === 'get_settings') {
    return {
      powerProfile: daemonProfile,
      fanModeCpu: 'Auto',
      fanModeGpu: 'Auto',
      fanDutyCpu: null,
      fanDutyGpu: null,
      keyboardBacklight: 'Off',
      keyboardCustom: null,
      ledMode: 'Auto',
      ledStatic: null,
      charge: 'full',
    };
  }
  if (cmd === 'set_power_profile') {
    daemonProfile = args?.profile as string;
    return undefined;
  }
  throw new Error(`unexpected command: ${cmd}`);
});

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async () => () => {}),
}));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, def?: unknown) => (typeof def === 'string' ? def : key),
  }),
}));

import Power from './Power';

function activeButton(name: string) {
  const btn = screen.getByRole('button', { name });
  return btn.className.includes('bg-accent');
}

beforeEach(() => {
  daemonProfile = 'Default';
  invoke.mockClear();
});

// Regression: after an apply succeeded, the settings-sync effect used to
// re-run on the busy flip (its deps included `busy`) with the *stale*
// settings snapshot fetched at mount, snapping the selection back to the
// old profile even though the hardware had already switched.
it('keeps the applied profile selected after a successful apply', async () => {
  render(<Power />);

  // Wait until the daemon's current profile has been adopted.
  await waitFor(() => expect(activeButton('Default')).toBe(true));

  fireEvent.click(screen.getByRole('button', { name: 'Performance' }));

  // Let the apply promise, state updates, and any follow-up fetches settle.
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith('set_power_profile', { profile: 'Performance' }),
  );
  await act(async () => {
    await new Promise((r) => setTimeout(r, 20));
  });

  expect(activeButton('Performance')).toBe(true);
  expect(activeButton('Default')).toBe(false);
});
