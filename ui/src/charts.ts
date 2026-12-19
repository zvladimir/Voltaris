// Chart widgets on the schematic: which curves a chart can show and how they are picked.
import type {
  ChartSeriesRef,
  ChartUnit,
  ChartWidget,
  Quantity,
  Timeline,
} from "./ipc";

export type Unit = ChartUnit;

/** Quantities of a block that share a unit (a chart has one axis, so one unit). */
export const BLOCK_QUANTITIES: Record<Unit, Quantity[]> = {
  V: ["VIn", "VOut"],
  A: ["IIn", "IOut"],
  W: ["PIn", "POut", "PLoss"],
};

/** Quantities of the whole system (all watts). */
export const SYSTEM_QUANTITIES: Quantity[] = ["PSources", "PLoads", "PLoss"];

export const UNITS: Unit[] = ["V", "A", "W"];

export function unitOf(q: Quantity): Unit {
  return q.startsWith("V") ? "V" : q.startsWith("I") ? "A" : "W";
}

/** Unit of the chart's axis. */
export const chartUnit = (chart: ChartWidget): Unit => chart.unit;

export const sameRef = (a: ChartSeriesRef, b: ChartSeriesRef): boolean =>
  a.block === b.block && a.quantity === b.quantity;

export function hasSeries(chart: ChartWidget, ref: ChartSeriesRef): boolean {
  return chart.series.some((s) => sameRef(s, ref));
}

/** Adds the curve when it is not shown, removes it when it is. */
export function toggleSeries(
  chart: ChartWidget,
  ref: ChartSeriesRef,
): ChartWidget {
  const series = hasSeries(chart, ref)
    ? chart.series.filter((s) => !sameRef(s, ref))
    : [...chart.series, ref];
  return { ...chart, series };
}

/** Switches the chart to another unit; curves of the old unit cannot stay on the same axis. */
export function changeUnit(chart: ChartWidget, unit: Unit): ChartWidget {
  const series = chart.series.filter((s) => unitOf(s.quantity) === unit);
  return { ...chart, unit, series };
}

export function newChart(id: string, title: string): ChartWidget {
  return {
    id,
    title,
    source: "Timeline",
    unit: "W",
    series: [{ block: null, quantity: "PSources" }, {
      block: null,
      quantity: "PLoads",
    }],
    width: 360,
    height: 220,
  };
}

export type Curve = { label: string; unit: string; values: (number | null)[] };

/**
 * The curves of `chart` found in `timeline`, in the chart's order. A curve whose data is not
 * there (the block was deleted, or the run is older) is left out.
 */
export function resolveSeries(
  chart: ChartWidget,
  timeline: Timeline,
  label: (ref: ChartSeriesRef) => string,
): Curve[] {
  const out: Curve[] = [];
  for (const ref of chart.series) {
    const found = timeline.series.find((s) =>
      s.block === ref.block && s.quantity === ref.quantity
    );
    if (found) {
      out.push({
        label: label(ref),
        unit: unitOf(ref.quantity),
        values: found.values,
      });
    }
  }
  return out;
}
