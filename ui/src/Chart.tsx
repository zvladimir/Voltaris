import { useEffect, useRef } from "react";
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import { formatSI } from "./units";
import { zoomRange } from "./zoom";

export type ChartSeries = {
  label: string;
  unit: string;
  values: (number | null)[];
};

/** Colours that stay apart from each other in both themes (taken from the CSS tokens). */
const PALETTE_LIGHT = [
  "#2563eb",
  "#d97706",
  "#16a34a",
  "#dc2626",
  "#7c3aed",
  "#0891b2",
  "#be185d",
];
const PALETTE_DARK = [
  "#6ea0ff",
  "#f59e0b",
  "#4ade80",
  "#ff7b72",
  "#a78bfa",
  "#22d3ee",
  "#f472b6",
];

function css(el: Element, name: string, fallback: string): string {
  return getComputedStyle(el).getPropertyValue(name)
    .trim() || fallback;
}

/**
 * A line chart of one or more series over a shared x axis (seconds). All series share the
 * y axis (they should have one unit); the axis ticks are written with SI prefixes.
 * Equal x values (jumps) draw as vertical edges.
 */
export default function Chart({
  xs,
  series,
  xUnit = "s",
  height = 200,
  fill = false,
}: {
  xs: (number | null)[];
  series: ChartSeries[];
  xUnit?: string;
  height?: number;
  /** Take the height of the parent (a resizable widget) instead of `height`. */
  fill?: boolean;
}) {
  const host = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    // Read from the element: a schematic theme can re-color just the canvas.
    const dark = getComputedStyle(el).colorScheme === "dark";
    const palette = dark ? PALETTE_DARK : PALETTE_LIGHT;
    const fg = css(el, "--muted", "#566070");
    const grid = css(el, "--border", "#c9ccd1");
    const unit = series[0]?.unit ?? "";
    // uPlot adds the axes and the legend to the height it is given; leave room for them.
    const plotHeight = () =>
      fill
        ? Math.max(60, el.clientHeight - (series.length > 1 ? 52 : 28))
        : height;
    const axis = (label: string, fmt: (v: number) => string): uPlot.Axis => ({
      stroke: fg,
      grid: { stroke: grid, width: 0.5 },
      ticks: { stroke: grid, width: 0.5 },
      font: "11px system-ui, sans-serif",
      values: (_u, ticks) => ticks.map(fmt),
      label,
      labelFont: "11px system-ui, sans-serif",
    });
    const options: uPlot.Options = {
      width: el.clientWidth || 400,
      height: plotHeight(),
      legend: { show: series.length > 1, live: false },
      cursor: { drag: { x: true, y: false } },
      scales: { x: { time: false } },
      axes: [
        axis("", (v) => formatSI(v, xUnit)),
        axis("", (v) => formatSI(v, unit)),
      ],
      series: [
        {},
        ...series.map((s, i) => ({
          label: s.label,
          stroke: palette[i % palette.length],
          width: 1.5,
          spanGaps: false,
          points: { show: false },
          value: (
            _u: uPlot,
            v: number | null,
          ) => (v == null ? "" : formatSI(v, s.unit)),
        })),
      ],
    };
    const plot = new uPlot(
      options,
      [xs, ...series.map((s) => s.values)] as uPlot.AlignedData,
      el,
    );
    // A pinch of the touchpad (Ctrl + wheel) zooms the x axis around the pointer; a double click
    // puts the whole curve back (uPlot does that itself). Other wheel turns scroll the panel or
    // zoom the schematic the chart sits on.
    const finite = xs.filter((v): v is number => v != null && Number.isFinite(v));
    const lo = finite.length ? Math.min(...finite) : 0;
    const hi = finite.length ? Math.max(...finite) : 0;
    const pinch = (e: WheelEvent) => {
      if (!(e.ctrlKey || e.metaKey) || !(hi > lo)) return;
      e.preventDefault();
      e.stopPropagation();
      const box = plot.over.getBoundingClientRect();
      const { min, max } = plot.scales.x;
      if (min == null || max == null || box.width <= 0) return;
      const [a, b] = zoomRange(min, max, (e.clientX - box.left) / box.width, e.deltaY, lo, hi);
      plot.setScale("x", { min: a, max: b });
    };
    plot.over.addEventListener("wheel", pinch, { passive: false });
    const resize = new ResizeObserver(() =>
      plot.setSize({ width: el.clientWidth, height: plotHeight() })
    );
    resize.observe(el);
    return () => {
      resize.disconnect();
      plot.over.removeEventListener("wheel", pinch);
      plot.destroy();
    };
  }, [xs, series, xUnit, height, fill]);

  return (
    <div
      ref={host}
      className={fill ? "chart fill" : "chart"}
      role="img"
      aria-label={series.map((s) => s.label).join(", ")}
    />
  );
}
