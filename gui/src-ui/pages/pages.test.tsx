// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';

type Args = Record<string, unknown> | undefined;

const daemon = {
  powerProfile: 'Default',
  profileOnAc: null as string | null,
  profileOnBattery: 'Silent' as string | null,
  fanModeCpu: 'Auto',
  fanModeGpu: 'Auto',
  fanDutyCpu: null,
  fanDutyGpu: null,
  keyboardBacklight: 'Off',
  keyboardCustom: null,
  ledMode: 'Auto',
  ledStatic: null as number | null,
  ledConfig: null as unknown,
  ledSleepMode: 'Animation',
  ledSleepStatic: null as number | null,
  ledSleepConfig: null as unknown,
  overheatAlertC: null as number | null,
  telemetryEnabled: true,
  charge: 'full',
};

const calls: [string, Args][] = [];
const invoke = vi.fn(async (cmd: string, args?: Args) => {
  calls.push([cmd, args]);
  if (cmd === 'get_settings') return { ...daemon };
  if (cmd === 'set_charge_range' || cmd === 'set_charge_intent') return { kind: 'applied' };
  if (cmd === 'set_overheat_alert') daemon.overheatAlertC = args?.threshold as number | null;
  return undefined;
});

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: Args) => invoke(cmd, args),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { resolvedLanguage: 'en' } }),
}));

import Battery, { rangeFromKey } from './Battery';
import Fans from './Fans';
import LedRing from './LedRing';
import Power from './Power';
import { clampRange } from './battery/CustomRange';
import { batteryStatus, capacityIsMeasured, usefulEta } from './battery/status';
import { PRESETS } from './led/presets';
import { useBoostStore } from '@/stores/boost';
import { useCapabilitiesStore, type Capabilities } from '@/stores/capabilities';
import { useTelemetryStore, type TelemetrySample } from '@/stores/telemetry';
import { toUnit } from '@/hooks/useTemperature';

const caps = {
  board: 'N155A',
  powerProfiles: ['Silent', 'Default', 'Performance'],
  fans: [
    { index: 'cpu', dutyMax: 220 },
    { index: 'gpu', dutyMax: 220 },
  ],
  ledOnOff: true,
  ledBrightness: true,
  ledAnimation: true,
  batteryInfo: true,
  chargeSupported: true,
  chargeCustomRange: [20, 100],
  chargePresets: [
    { name: 'full', key: 'full', range: null },
    { name: 'balanced', key: 'preserve:70-80', range: [70, 80] },
  ],
} as unknown as Capabilities;

function sample(desired: string, healthPct = 104.2): TelemetrySample {
  return {
    cpuTempC: 50,
    sysTempC: 40,
    cpuFanRpm: 2000,
    gpuFanRpm: 2000,
    batteryPercent: 71,
    battery: {
      healthPct,
      cycles: 57,
      designMah: 5200,
      fullMah: 5000,
      remainingMah: 3550,
      fullWh: 77,
      remainingWh: 54.7,
      voltageMv: 15800,
      cellMv: 3950,
      currentMa: -1200,
      powerW: -18.96,
      etaMin: 177,
    },
    charge: { desired, effective: desired, limitMin: 0, limitMax: 0, pending: null },
    acConnected: false,
    fanBoostLeftS: null,
    timestampMs: Date.now(),
  };
}

const sent = (cmd: string) => calls.filter(([c]) => c === cmd).map(([, a]) => a);

beforeEach(() => {
  calls.length = 0;
  Object.assign(daemon, {
    ledMode: 'Auto',
    ledConfig: null,
    ledSleepMode: 'Animation',
    ledSleepConfig: PRESETS.sleep,
    overheatAlertC: null,
  });
  useCapabilitiesStore.setState({ caps });
  useBoostStore.setState({ until: null });
  useTelemetryStore.setState({ latest: sample('full'), history: [] });
});
afterEach(cleanup);

describe('custom charge range', () => {
  it('keeps a gap between the ends and stays inside the bounds', () => {
    expect(clampRange([90, 80], 'min', [20, 100])).toEqual([90, 95]);
    expect(clampRange([99, 100], 'min', [20, 100])).toEqual([95, 100]);
    expect(clampRange([60, 50], 'max', [20, 100])).toEqual([45, 50]);
    expect(clampRange([20, 10], 'max', [20, 100])).toEqual([20, 25]);
  });

  it('only recognises explicit ranges', () => {
    expect(rangeFromKey('preserve:45-65')).toEqual([45, 65]);
    expect(rangeFromKey('preserve')).toBeNull();
    expect(rangeFromKey('full')).toBeNull();
    expect(rangeFromKey(null)).toBeNull();
  });

  it('sends the range that is on screen', async () => {
    useTelemetryStore.setState({ latest: sample('preserve:45-65') });
    render(<Battery />);
    const [, to] = screen.getAllByRole('slider');
    fireEvent.change(to!, { target: { value: '75' } });
    fireEvent.click(screen.getByRole('button', { name: 'battery.custom.apply' }));
    await waitFor(() => expect(sent('set_charge_range')).toEqual([{ min: 45, max: 75 }]));
  });

  it('is not offered where the firmware owns the thresholds', () => {
    useCapabilitiesStore.setState({ caps: { ...caps, chargeCustomRange: null } });
    render(<Battery />);
    expect(screen.queryAllByRole('slider')).toHaveLength(0);
  });
});

describe('battery condition', () => {
  it('caps health at 100 and hides without a gauge', () => {
    const { unmount } = render(<Battery />);
    expect(screen.getByText('battery.gauge.health').parentElement!.textContent).toContain('100%');
    expect(screen.getByRole('meter').getAttribute('aria-valuenow')).toBe('71');
    unmount();

    useTelemetryStore.setState({ latest: { ...sample('full'), battery: null } });
    render(<Battery />);
    expect(screen.queryByText('battery.gauge.title')).toBeNull();
  });

  it('explains what the battery is doing', () => {
    const base = sample('full').battery!;
    const at = (currentMa: number, soc: number, ac: boolean | null, limit = [70, 80]) =>
      batteryStatus({
        gauge: { ...base, currentMa },
        soc,
        acConnected: ac,
        limitMin: limit[0]!,
        limitMax: limit[1]!,
      });
    expect(at(1200, 50, true)).toEqual({ kind: 'charging', toLimit: true });
    expect(at(1200, 50, true, [0, 0])).toEqual({ kind: 'charging', toLimit: false });
    expect(at(-900, 50, false)).toEqual({ kind: 'discharging' });
    expect(at(0, 80, true)).toEqual({ kind: 'held' });
    expect(at(0, 74, true)).toEqual({ kind: 'held' });
    expect(at(0, 50, true)).toEqual({ kind: 'idle' });
    expect(at(0, 100, true, [0, 0])).toEqual({ kind: 'full' });
  });

  it('shows only what the controller measures', () => {
    const real = sample('full');
    expect(capacityIsMeasured(real.battery!)).toBe(true);

    // What a real N155A reports: the factory constant after 167 cycles
    useTelemetryStore.setState({
      latest: {
        ...real,
        battery: { ...real.battery!, designMah: 5200, fullMah: 5200, healthPct: 100, cycles: 167 },
      },
    });
    render(<Battery />);
    expect(screen.queryByText('battery.gauge.health')).toBeNull();
    expect(screen.queryByText('battery.gauge.energy')).toBeNull();
    expect(screen.getByText('battery.gauge.cycles').parentElement!.textContent).toContain('167');
    expect(screen.getByText('battery.gauge.voltage')).toBeTruthy();
    expect(screen.getByText('battery.gauge.power_out')).toBeTruthy();
  });

  it('hides estimates that mean nothing', () => {
    expect(usefulEta(177)).toEqual({ h: 2, m: 57 });
    expect(usefulEta(0)).toBeNull();
    expect(usefulEta(9000)).toBeNull();
  });
});

describe('LED ring page', () => {
  it('shows the sleep effect stored in the daemon and changes only that one', async () => {
    render(<LedRing />);
    const sleep = screen.getByRole('button', { name: 'led.preset.sleep' });
    await waitFor(() => expect(sleep.className).toContain('bg-accent'));

    fireEvent.click(screen.getByRole('button', { name: 'led.sleep.off' }));
    await waitFor(() =>
      expect(sent('set_led_on_sleep')).toEqual([{ mode: { kind: 'custom', value: 0 } }]),
    );
    expect(sent('set_led_mode')).toHaveLength(0);
  });

  it('turns the overheat alarm on with the threshold on screen, then off', async () => {
    render(<LedRing />);
    const toggle = screen.getByRole('switch', { name: 'led.overheat.title' });
    await waitFor(() => expect((toggle as HTMLButtonElement).disabled).toBe(false));

    fireEvent.click(toggle);
    await waitFor(() => expect(sent('set_overheat_alert')).toEqual([{ threshold: 95 }]));
    await act(async () => new Promise((r) => setTimeout(r, 20)));
    expect(toggle.getAttribute('aria-checked')).toBe('true');

    fireEvent.click(toggle);
    await waitFor(() => expect(sent('set_overheat_alert')).toHaveLength(2));
    expect(sent('set_overheat_alert')[1]).toEqual({ threshold: null });
  });

  // The config used to be dropped on the way, so a custom animation reopened as "Smooth"
  it('restores the running animation instead of the default one', async () => {
    daemon.ledMode = 'Animation';
    daemon.ledConfig = PRESETS.toxic;
    render(<LedRing />);
    await screen.findByText('led.animation.builder');
    fireEvent.click(screen.getAllByRole('button', { name: '100%' })[0]!);
    await waitFor(() =>
      expect(sent('set_led_mode')).toEqual([
        { mode: { kind: 'animation', config: { ...PRESETS.toxic, max_brightness: 'Max100Percent' } } },
      ]),
    );
  });
});

describe('fan boost', () => {
  it('counts down and picking a mode ends it', async () => {
    render(<Fans />);
    fireEvent.click(screen.getAllByRole('button', { name: 'fans.boost.minutes' })[1]!);
    expect((await screen.findByRole('timer')).textContent).toBe('3:00');
    expect(sent('boost_fans')).toEqual([{ seconds: 180 }]);

    fireEvent.click(screen.getAllByRole('button', { name: 'fans.mode.auto' })[0]!);
    await waitFor(() => expect(screen.queryByRole('timer')).toBeNull());
  });
});

it('follows the boost the daemon reports, also one started before the app', () => {
  const { sync } = useBoostStore.getState();
  sync(100);
  const until = useBoostStore.getState().until!;
  expect(Math.round((until - Date.now()) / 1000)).toBe(100);
  sync(99);
  expect(useBoostStore.getState().until).toBe(until);
  sync(null);
  expect(useBoostStore.getState().until).toBeNull();
});

it('changes the rule for one power source without losing the other', async () => {
  render(<Power />);
  const perf = screen.getAllByRole('button', { name: 'overview.profile.performance' })[1]!;
  await waitFor(() => expect((perf as HTMLButtonElement).disabled).toBe(false));
  fireEvent.click(perf);
  await waitFor(() =>
    expect(sent('set_source_profiles')).toEqual([{ ac: 'Performance', battery: 'Silent' }]),
  );
});

it('converts temperatures', () => {
  expect(toUnit(100, 'fahrenheit')).toBe(212);
  expect(toUnit(37, 'celsius')).toBe(37);
});
