import { useSettingsStore, type TempUnit } from '@/stores/settings';

/** Converts a Celsius reading, the only unit the daemon speaks. */
export function toUnit(celsius: number, unit: TempUnit): number {
  return unit === 'fahrenheit' ? celsius * 1.8 + 32 : celsius;
}

/** Temperature display in the unit picked in Settings. */
export function useTemperature() {
  const unit = useSettingsStore((s) => s.tempUnit);
  return {
    unit,
    label: unit === 'fahrenheit' ? '°F' : '°C',
    convert: (celsius: number) => Math.round(toUnit(celsius, unit)),
  };
}
