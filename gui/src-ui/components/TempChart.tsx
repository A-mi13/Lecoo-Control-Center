import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import UPlotReact from 'uplot-react';
import type uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import type { TelemetrySample } from '@/stores/telemetry';
import { toUnit, useTemperature } from '@/hooks/useTemperature';
import { useResolvedTheme } from '@/hooks/useResolvedTheme';

interface Props {
  samples: TelemetrySample[];
  rangeSeconds: number;
  height?: number;
}

/** uPlot draws on a canvas, which can't resolve var(--…) and falls back to black. */
function cssColor(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

export function TempChart({ samples, rangeSeconds, height = 200 }: Props) {
  const { unit } = useTemperature();
  const { i18n } = useTranslation();
  const locale = i18n.resolvedLanguage;
  const theme = useResolvedTheme();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(0);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? 0;
      setWidth(Math.max(1, Math.floor(w)));
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const data = useMemo<uPlot.AlignedData>(() => {
    const nowSec = Date.now() / 1000;
    const cutoff = nowSec - rangeSeconds;
    const filtered = samples.filter((s) => s.timestampMs / 1000 >= cutoff);
    const x = filtered.map((s) => s.timestampMs / 1000);
    const cpu = filtered.map((s) => toUnit(s.cpuTempC, unit));
    const sys = filtered.map((s) => toUnit(s.sysTempC, unit));
    return [x, cpu, sys];
  }, [samples, rangeSeconds, unit]);

  const options = useMemo<uPlot.Options>(
    () => ({
      width: width || 600,
      height,
      cursor: { drag: { x: false, y: false } },
      legend: { show: false },
      scales: { x: { time: true }, y: { auto: true } },
      axes: [
        {
          // The built-in labels are always US style, 12:20pm
          space: 90,
          values: (_u, splits) =>
            splits.map((sec) => new Date(sec * 1000).toLocaleTimeString(locale)),
          stroke: cssColor('--color-mute'),
          grid: { stroke: cssColor('--color-border'), width: 0.5 },
        },
        {
          stroke: cssColor('--color-mute'),
          grid: { stroke: cssColor('--color-border'), width: 0.5 },
        },
      ],
      series: [
        {},
        {
          label: 'CPU',
          stroke: cssColor('--color-warn'),
          width: 2,
          fill: 'rgba(240,136,62,0.18)',
        },
        {
          label: 'System',
          stroke: cssColor('--color-accent'),
          width: 2,
          fill: 'rgba(88,166,255,0.12)',
        },
      ],
    }),
    // `theme` isn't read here, but cssColor() returns different values after it changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [width, height, theme, locale],
  );

  const ready = width > 0 && (data[0]?.length ?? 0) > 0;

  return (
    <div ref={containerRef} className="w-full" style={{ minHeight: height }}>
      {ready ? <UPlotReact options={options} data={data} /> : null}
    </div>
  );
}
