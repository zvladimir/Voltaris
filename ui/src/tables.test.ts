import { assertEquals } from "jsr:@std/assert@1";
import {
  blockValue,
  columnUnit,
  formatCell,
  newTable,
  systemValue,
  toggleBlock,
  toggleColumn,
  visibleBlocks,
} from "./tables.ts";
import type { BlockResult, OpResult } from "./ipc.ts";

const r = (o: Partial<BlockResult>): BlockResult => ({
  v_in: null,
  v_out: null,
  i_in: null,
  i_out: null,
  p_in: null,
  p_out: null,
  p_loss: null,
  eta: null,
  ...o,
});

Deno.test("units and values per column", () => {
  assertEquals(
    ["VIn", "IOut", "PLoss", "Eta"].map((c) => columnUnit(c as never)),
    ["V", "A", "W", "%"],
  );
  const res = r({ v_in: 12, i_out: 0.5, eta: 0.9 });
  assertEquals(blockValue("VIn", res), 12);
  assertEquals(blockValue("IOut", res), 0.5);
  assertEquals(blockValue("PIn", res), null, "a quantity the block lacks");
  assertEquals(blockValue("VIn", undefined), null, "no result at all");
});

Deno.test("the system row takes totals and has no voltages or currents", () => {
  const result = {
    summary: { p_sources: 10, p_loads: 8, p_loss: 2, eta: 0.8 },
  } as OpResult;
  assertEquals(
    ["PIn", "POut", "PLoss", "Eta", "VIn", "IIn"].map((c) =>
      systemValue(c as never, result)
    ),
    [10, 8, 2, 0.8, null, null],
  );
  assertEquals(systemValue("PIn", null), null);
  assertEquals(
    systemValue(
      "Eta",
      {
        summary: { p_sources: 0, p_loads: 0, p_loss: 0, eta: null },
      } as OpResult,
    ),
    null,
  );
});

Deno.test("cells are shown with SI prefixes, efficiency as a percentage", () => {
  assertEquals(formatCell("VIn", 11.9), "11.9 V");
  assertEquals(formatCell("IIn", 0.0123), "12.3 mA");
  assertEquals(formatCell("Eta", 0.906), "90.6 %");
  assertEquals(formatCell("PIn", null), "—");
});

Deno.test("toggling columns keeps their natural order, toggling blocks appends", () => {
  const t = { ...newTable("t", "x", ["a"]), columns: ["VIn", "PIn"] as never };
  assertEquals(toggleColumn(t, "IOut").columns, ["VIn", "IOut", "PIn"]);
  assertEquals(toggleColumn(t, "VIn").columns, ["PIn"]);
  assertEquals(toggleBlock(t, "b").blocks, ["a", "b"]);
  assertEquals(toggleBlock(toggleBlock(t, "b"), "a").blocks, ["b"]);
});

Deno.test("rows of deleted blocks are skipped", () => {
  const t = newTable("t", "x", ["a", "gone", "b"]);
  assertEquals(visibleBlocks(t, ["b", "a", "c"]), ["a", "b"]);
});
