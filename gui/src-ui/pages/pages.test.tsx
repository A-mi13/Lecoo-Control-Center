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

vi.stubGlobal(
  'ResizeObserver',
  class {
    observe() {}
    disconnect() {}
  },
);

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
vi.mock('uplot-react', () => ({ default: () => null }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { resolvedLanguage: 'en' } }),
}));

import { MemoryRouter } from 'react-router-dom';
import Battery from './Battery';
import Fans from './Fans';
import LedRing from './LedRing';
import Power from './Power';
import Keyboard from './Keyboard';
import Overview from './Overview';
import { clampRange, rangeFromKey } from './battery/range';
import { batteryStatus, capacityIsMeasured, usefulEta } from './battery/status';
import { breathKeyframes } from '@/components/laptop/PowerRing';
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
  kbdOnOff: true,
  kbdLevels: true,
  kbdCustom: true,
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

  it('edits a draft and sends nothing until it is applied', async () => {
    render(<Battery />);
    expect(screen.queryAllByRole('slider')).toHaveLength(0);

    fireEvent.click(screen.getByRole('radio', { name: /battery.custom.title/ }));
    const [, to] = screen.getAllByRole('slider');
    fireEvent.change(to!, { target: { value: '90' } });
    expect(sent('set_charge_range')).toHaveLength(0);

    fireEvent.click(screen.getByRole('button', { name: 'common.apply' }));
    await waitFor(() => expect(sent('set_charge_range')).toEqual([{ min: 70, max: 90 }]));
  });

  it('can be set without dragging anything', async () => {
    render(<Battery />);
    fireEvent.click(screen.getByRole('radio', { name: /battery.custom.title/ }));
    const from = screen.getByRole('spinbutton', { name: 'battery.custom.from' });
    fireEvent.change(from, { target: { value: '55' } });
    fireEvent.blur(from);
    fireEvent.click(screen.getByRole('button', { name: 'common.apply' }));
    await waitFor(() => expect(sent('set_charge_range')).toEqual([{ min: 55, max: 80 }]));
  });

  it('is not offered where the firmware owns the thresholds', () => {
    useCapabilitiesStore.setState({ caps: { ...caps, chargeCustomRange: null } });
    render(<Battery />);
    expect(screen.queryByRole('radio', { name: /battery.custom.title/ })).toBeNull();
  });
});

describe('battery condition', () => {
  it('works on a board without a gauge', () => {
    useTelemetryStore.setState({ latest: { ...sample('full'), battery: null } });
    render(<Battery />);
    expect(screen.getByRole('meter').getAttribute('aria-valuenow')).toBe('71');
    expect(screen.getByText('battery.status.discharging')).toBeTruthy();
    expect(screen.queryByText('battery.fact.cycles')).toBeNull();
  });

  it('explains what the battery is doing', () => {
    const at = (
      currentMa: number | null,
      soc: number,
      acConnected: boolean | null,
      [limitMin, limitMax]: [number, number] = [70, 80],
    ) => batteryStatus({ currentMa, soc, acConnected, limitMin, limitMax });
    expect(at(1200, 50, true)).toBe('charging');
    expect(at(-900, 50, false)).toBe('discharging');
    expect(at(0, 80, true)).toBe('held');
    expect(at(0, 74, true)).toBe('held');
    expect(at(0, 50, true)).toBe('idle');
    expect(at(0, 100, true, [0, 0])).toBe('full');
    // No gauge: the adapter and the limit are all there is to go by
    expect(at(null, 74, true)).toBe('charging');
    expect(at(null, 80, true)).toBe('held');
    expect(at(null, 50, false)).toBe('discharging');
    expect(at(null, 50, null)).toBe('idle');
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
    expect(screen.queryByText('battery.fact.health')).toBeNull();
    expect(screen.queryByText('battery.fact.energy')).toBeNull();
    expect(screen.getByText('battery.fact.cycles').parentElement!.textContent).toContain('167');
    expect(screen.getByText('battery.fact.voltage')).toBeTruthy();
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
    const sleep = screen.getByRole<HTMLSelectElement>('combobox', { name: 'led.sleep.title' });
    await waitFor(() => expect(sleep.value).toBe('sleep'));

    fireEvent.change(sleep, { target: { value: 'off' } });
    await waitFor(() =>
      expect(sent('set_led_on_sleep')).toEqual([{ mode: { kind: 'custom', value: 0 } }]),
    );
    expect(sent('set_led_mode')).toHaveLength(0);
  });

  it('marks the running preset, and none for a hand-made one', async () => {
    daemon.ledMode = 'Animation';
    daemon.ledConfig = PRESETS.toxic;
    const { unmount } = render(<LedRing />);
    const toxic = await screen.findByRole('radio', { name: 'led.preset.toxic' });
    expect(toxic.getAttribute('aria-checked')).toBe('true');
    unmount();

    daemon.ledConfig = { ...PRESETS.toxic, max_brightness: 'Max25Percent' };
    render(<LedRing />);
    const again = await screen.findByRole('radio', { name: 'led.preset.toxic' });
    await waitFor(() => expect(again.getAttribute('aria-checked')).toBe('false'));
  });

  it('never flashes the preview more than three times a second', () => {
    for (const config of Object.values(PRESETS)) {
      expect(breathKeyframes(config).duration).toBeGreaterThanOrEqual(1000 / 3);
    }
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
    fireEvent.click(await screen.findByRole('radio', { name: '100%' }));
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
    fireEvent.click(screen.getAllByRole('button', { name: 'common.minutes' })[1]!);
    expect((await screen.findByRole('timer')).textContent).toBe('3:00');
    expect(sent('boost_fans')).toEqual([{ seconds: 180 }]);

    fireEvent.click(screen.getAllByRole('radio', { name: 'fans.mode.full' })[0]!);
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
  // The big card first, then the plugged-in rule
  const perf = screen.getAllByRole('radio', { name: /power.profile.performance/ })[1]!;
  await waitFor(() =>
    expect(perf.closest('[role=radiogroup]')!.getAttribute('aria-busy')).toBeNull(),
  );
  fireEvent.click(perf);
  await waitFor(() =>
    expect(sent('set_source_profiles')).toEqual([{ ac: 'Performance', battery: 'Silent' }]),
  );
});

describe('keyboard use', () => {
  it('moves through a group with the arrows and leaves it with Tab', async () => {
    render(<Keyboard />);
    const off = screen.getByRole('radio', { name: 'keyboard.presets.off' });
    await waitFor(() => expect(off.getAttribute('aria-checked')).toBe('true'));
    expect(screen.getAllByRole('radio').filter((r) => r.tabIndex === 0)).toEqual([off]);

    fireEvent.keyDown(off, { key: 'ArrowRight' });
    await waitFor(() =>
      expect(sent('set_keyboard_backlight')).toEqual([{ level: { kind: 'low' } }]),
    );
  });

  it('lights the drawing while the slider is dragged, the hardware only after', async () => {
    render(<Keyboard />);
    const slider = screen.getByRole('slider') as HTMLInputElement;
    await waitFor(() => expect(slider.disabled).toBe(false));
    const light = () => Number(screen.getByTestId('backlight').style.opacity);

    const seen = [0, 64, 128, 192, 255].map((v) => {
      fireEvent.change(slider, { target: { value: String(v) } });
      return light();
    });
    expect(seen[0]).toBe(0);
    expect(seen[4]).toBe(1);
    // Every quarter of the way has to make a difference one can see
    seen.slice(1).forEach((v, i) => expect(v - seen[i]).toBeGreaterThan(0.15));
    expect(sent('set_keyboard_backlight')).toHaveLength(0);

    fireEvent.pointerUp(slider);
    await waitFor(() =>
      expect(sent('set_keyboard_backlight')).toEqual([{ level: { kind: 'custom', value: 255 } }]),
    );
  });

  it('does not apply a slider the focus only passes over', async () => {
    render(<Keyboard />);
    const slider = screen.getByRole('slider');
    await waitFor(() => expect((slider as HTMLInputElement).disabled).toBe(false));
    fireEvent.keyUp(slider, { key: 'Tab' });
    expect(sent('set_keyboard_backlight')).toHaveLength(0);
    fireEvent.keyUp(slider, { key: 'ArrowRight' });
    await waitFor(() => expect(sent('set_keyboard_backlight')).toHaveLength(1));
  });
});

it('shows fan modes set elsewhere for what they are', async () => {
  daemon.fanModeCpu = 'Custom';
  render(<Fans />);
  await screen.findByText('fans.description.custom');
  daemon.fanModeCpu = 'Auto';
});

it('renders the overview and leads to the battery page', () => {
  render(
    <MemoryRouter>
      <Overview />
    </MemoryRouter>,
  );
  expect(screen.getByRole('link').getAttribute('href')).toBe('/battery');
  expect(screen.getByText('overview.cpu_fan')).toBeTruthy();
});

it('converts temperatures', () => {
  expect(toUnit(100, 'fahrenheit')).toBe(212);
  expect(toUnit(37, 'celsius')).toBe(37);
});
