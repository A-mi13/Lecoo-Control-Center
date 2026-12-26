import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import UPlotReact from 'uplot-react';
import type uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import type { TelemetrySample } from '@/stores/telemetry';
import { useResolvedTheme } from '@/hooks/useResolvedTheme';

export interface Series {
  label: string;
  /** Name of a --color-* token. */
  color: string;
  /** Told apart by the pattern as well, colour alone isn't enough. */
  dashed?: boolean;
  pick: (s: TelemetrySample) => number;
}

interface Props {
  samples: TelemetrySample[];
  rangeSeconds: number;
  /** Keep a stable reference, the plot is rebuilt when it changes. */
  series: Series[];
  unit: string;
  /** Smallest span of the value axis, so that noise stays small. */
  minSpan: number;
  height?: number;
}

/** uPlot draws on a canvas, which can't resolve var(--…) and falls back to black. */
function cssColor(token: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(`--color-${token}`).trim();
}

export function LineChart({ samples, rangeSeconds, series, unit, minSpan, height = 236 }: Props) {
  const { i18n } = useTranslation();
  const theme = useResolvedTheme();
  const locale = i18n.resolvedLanguage;
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(0);
  // Index under the pointer: the legend shows that moment instead of the last one
  const [hover, setHover] = useState<number | null>(null);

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
    const last = samples[samples.length - 1]?.timestampMs ?? 0;
    const visible = samples.filter((s) => s.timestampMs >= last - rangeSeconds * 1000);
    return [
      visible.map((s) => s.timestampMs / 1000),
      ...series.map((line) => visible.map(line.pick)),
    ] as uPlot.AlignedData;
  }, [samples, rangeSeconds, series]);

  const options = useMemo<uPlot.Options>(() => {
    const axis = {
      stroke: cssColor('mute'),
      font: `12px ${getComputedStyle(document.body).fontFamily}`,
      grid: { stroke: cssColor('line'), width: 1 },
      ticks: { show: false },
    };
    return {
      width: width || 600,
      height,
      padding: [8, 8, 0, 0],
      cursor: { drag: { x: false, y: false }, points: { size: 8 } },
      legend: { show: false },
      hooks: { setCursor: [(u) => setHover(u.cursor.idx ?? null)] },
      scales: {
        x: { time: true },
        y: {
          range: (_u, min, max) => {
            const pad = Math.max(minSpan - (max - min), (max - min) * 0.2) / 2;
            return [Math.max(0, min - pad), max + pad];
          },
        },
      },
      axes: [
        {
          ...axis,
          // The built-in labels are always US style, 12:20pm
          space: 110,
          size: 28,
          values: (_u, splits) =>
            splits.map((sec) =>
              new Date(sec * 1000).toLocaleTimeString(
                locale,
                rangeSeconds > 300 ? { hour: '2-digit', minute: '2-digit' } : undefined,
              ),
            ),
        },
        { ...axis, size: 48 },
      ],
      series: [
        {},
        ...series.map((line) => ({
          label: line.label,
          stroke: cssColor(line.color),
          width: 2,
          dash: line.dashed ? [6, 4] : undefined,
          points: { show: false },
        })),
      ],
    };
    // `theme` isn't read here, but cssColor() returns different values after it changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [width, height, theme, locale, series, minSpan, rangeSeconds]);

  const count = data[0].length;
  const at = hover != null && hover < count ? hover : count - 1;
  const ready = width > 0 && count > 1;

  return (
    <div>
      <div className="flex items-center gap-5 h-5 text-sm">
        {series.map((line, i) => (
          <span key={line.label} className="flex items-center gap-2">
            <svg aria-hidden width={20} height={4}>
              <line
                x1={0}
                x2={20}
                y1={2}
                y2={2}
                stroke={`var(--color-${line.color})`}
                strokeWidth={2}
                strokeDasharray={line.dashed ? '6 4' : undefined}
              />
            </svg>
            <span className="text-mute">{line.label}</span>
            <span className="font-semibold text-strong">
              {count > 0 ? `${Math.round(data[i + 1]?.[at] ?? 0)} ${unit}` : '—'}
            </span>
          </span>
        ))}
        {hover != null && ready ? (
          <span className="text-mute ml-auto">
            {new Date((data[0][at] ?? 0) * 1000).toLocaleTimeString(locale)}
          </span>
        ) : null}
      </div>
      <div ref={containerRef} className="mt-2" style={{ height }} onMouseLeave={() => setHover(null)}>
        {ready ? <UPlotReact options={options} data={data} /> : null}
      </div>
    </div>
  );
}
