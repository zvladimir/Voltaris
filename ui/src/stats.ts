// Summary statistics of measurement series (used by perf.ts; kept free of the DOM for tests).

export type Summary = {
  series: string;
  count: number;
  median: number;
  p95: number;
  max: number;
};

/** Count, median, 95th percentile and maximum of each series, sorted by name. */
export function summarize(data: Map<string, number[]>): Summary[] {
  return [...data.entries()]
    .filter(([, v]) => v.length > 0)
    .map(([series, values]) => {
      const sorted = [...values].sort((a, b) => a - b);
      const at = (q: number) =>
        sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
      const round = (x: number) => Math.round(x * 10) / 10;
      return {
        series,
        count: sorted.length,
        median: round(at(0.5)),
        p95: round(at(0.95)),
        max: round(sorted[sorted.length - 1]),
      };
    })
    .sort((a, b) => a.series.localeCompare(b.series));
}
