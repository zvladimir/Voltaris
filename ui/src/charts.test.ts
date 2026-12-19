import { assertEquals } from "jsr:@std/assert@1";
import {
  changeUnit,
  chartUnit,
  newChart,
  resolveSeries,
  toggleSeries,
  unitOf,
} from "./charts.ts";
import type { Timeline } from "./ipc.ts";

const loads = { block: null, quantity: "PLoads" } as const;
const bv = { block: "b1", quantity: "VOut" } as const;

Deno.test("units follow the quantity", () => {
  assertEquals(["VIn", "VOut"].map((q) => unitOf(q as never)), ["V", "V"]);
  assertEquals(["IIn", "IOut"].map((q) => unitOf(q as never)), ["A", "A"]);
  assertEquals(
    ["PIn", "POut", "PLoss", "PSources", "PLoads"].map((q) =>
      unitOf(q as never)
    ),
    ["W", "W", "W", "W", "W"],
  );
  assertEquals(chartUnit({ ...newChart("c", "t"), unit: "V" }), "V");
  assertEquals(chartUnit(newChart("c", "t")), "W");
});

Deno.test("toggling a curve adds and removes it", () => {
  const c = newChart("c", "t");
  const without = toggleSeries(c, loads);
  assertEquals(without.series.length, c.series.length - 1);
  assertEquals(
    toggleSeries(without, loads).series.some((s) => s.quantity === "PLoads"),
    true,
  );
  assertEquals(toggleSeries(c, bv).series.at(-1), bv, "new curves go last");
});

Deno.test("changing the unit drops curves that no longer fit and keeps the unit when empty", () => {
  const c = {
    ...newChart("c", "t"),
    series: [loads, { block: "b1", quantity: "VIn" } as const],
  };
  assertEquals(changeUnit(c, "W").series, [loads]);
  const v = changeUnit(c, "V");
  assertEquals([v.unit, v.series], ["V", [{ block: "b1", quantity: "VIn" }]]);
  // Nothing fits: the axis is still in the unit that was asked for.
  const a = changeUnit({ ...c, series: [loads] }, "A");
  assertEquals([a.unit, a.series], ["A", []]);
  assertEquals(chartUnit(a), "A");
});

Deno.test("resolving curves skips data that is missing and keeps the chart's order", () => {
  const tl = {
    times: [0, 1],
    series: [
      { block: null, quantity: "PSources", values: [1, 2] },
      { block: null, quantity: "PLoads", values: [3, 4] },
      { block: "b1", quantity: "VOut", values: [5, 5] },
    ],
    energy: [],
    peaks: [],
    missing: 0,
  } as Timeline;
  const chart = {
    ...newChart("c", "t"),
    series: [bv, { block: "gone", quantity: "VOut" } as const, loads],
  };
  const got = resolveSeries(
    chart,
    tl,
    (r) => `${r.block ?? "sys"}.${r.quantity}`,
  );
  assertEquals(got.map((g) => g.label), ["b1.VOut", "sys.PLoads"]);
  assertEquals(got[1].values, [3, 4]);
  assertEquals(got[0].unit, "V");
});
