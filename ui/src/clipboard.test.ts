import { assert, assertEquals, assertNotEquals } from "jsr:@std/assert@1";
import { buildPaste, copyBlocks, deleteOp, uniqueName } from "./clipboard.ts";
import type { Block, Project } from "./ipc.ts";

const block = (id: string, name: string): Block => ({
  id,
  kind: "Converter",
  name,
  ports: [{ name: "in", direction: "In" }, { name: "out", direction: "Out" }],
  params: { vout: 5 },
  curves: [],
  formulas: { efficiency: "min(1, vout / Vin)" },
  limits: { i_out_max: 3 },
  limit_formulas: {},
  diode_points: [],
  ranges: {},
  component: { id: "converter.ldo", version: 1 },
  profile: null,
  custom: null,
  geometry: null,
  group: null,
  twin: null,
  enabled: true,
});

const wire = (id: string, from: string, to: string) => ({
  id,
  from: { block: from, port: "out" },
  to: { block: to, port: "in" },
});

const project = (): Project => ({
  name: "p",
  blocks: [block("a", "Buck 1"), block("b", "LDO"), block("c", "Load")],
  wires: [wire("w1", "a", "b"), wire("w2", "b", "c")],
  layout: { a: { x: 0, y: 0 }, b: { x: 100, y: 50 }, c: { x: 200, y: 0 } },
  variables: [],
  scenarios: [],
  components: [],
  profiles: [],
  charts: [],
  tables: [],
  texts: [],
    pages: [],
  groups: [],
});

function counter() {
  let n = 0;
  return () => `new-${++n}`;
}

Deno.test("copy keeps only wires between the copied blocks", () => {
  const clip = copyBlocks(project(), ["a", "b"])!;
  assertEquals(clip.blocks.map((b) => b.id), ["a", "b"]);
  assertEquals(clip.wires.map((w) => w.id), ["w1"]);
  assertEquals(clip.positions.b, { x: 100, y: 50 });
  assertEquals(copyBlocks(project(), []), null);
  assertEquals(copyBlocks(project(), ["nope"]), null);
});

Deno.test("copy is a snapshot", () => {
  const p = project();
  const clip = copyBlocks(p, ["a"])!;
  p.blocks[0].params.vout = 99;
  assertEquals(clip.blocks[0].params.vout, 5);
});

Deno.test("paste makes new ids, unique names, moved positions and rewired copies", () => {
  const p = project();
  const clip = copyBlocks(p, ["a", "b"])!;
  const { op, ids } = buildPaste(p, clip, { x: 30, y: 30 }, counter());
  assertEquals(ids, ["new-1", "new-2"]);
  assert("Batch" in op && op.Batch !== undefined);
  const ops = op.Batch!.ops;
  assertEquals(ops.length, 3);
  const [first, second, conn] = ops as [
    { AddBlock: { block: Block; pos: { x: number; y: number } } },
    { AddBlock: { block: Block; pos: { x: number; y: number } } },
    { Connect: { wire: ReturnType<typeof wire> } },
  ];
  assertEquals(first.AddBlock.block.name, "Buck 2");
  assertEquals(second.AddBlock.block.name, "LDO 2");
  assertEquals(first.AddBlock.pos, { x: 30, y: 30 });
  assertEquals(second.AddBlock.pos, { x: 130, y: 80 });
  // Everything but the identity is kept.
  assertEquals(first.AddBlock.block.formulas, p.blocks[0].formulas);
  assertEquals(first.AddBlock.block.component, p.blocks[0].component);
  assertNotEquals(first.AddBlock.block.id, "a");
  assertEquals(conn.Connect.wire.from.block, "new-1");
  assertEquals(conn.Connect.wire.to.block, "new-2");
  assertEquals(conn.Connect.wire.id, "new-3");
});

Deno.test("pasting twice does not reuse names", () => {
  const p = project();
  const clip = copyBlocks(p, ["a"])!;
  const first = buildPaste(p, clip, { x: 0, y: 0 }, counter());
  // Apply the first paste to the project, as the core would.
  const added =
    (first.op as { Batch: { ops: { AddBlock: { block: Block } }[] } }).Batch
      .ops[0].AddBlock.block;
  p.blocks.push(added);
  const second = buildPaste(p, clip, { x: 0, y: 0 }, counter());
  const name =
    (second.op as { Batch: { ops: { AddBlock: { block: Block } }[] } }).Batch
      .ops[0].AddBlock.block.name;
  assertEquals(added.name, "Buck 2");
  assertEquals(name, "Buck 3");
});

Deno.test("a name that is free is kept (paste after cut)", () => {
  const p = project();
  const clip = copyBlocks(p, ["c"])!;
  p.blocks = p.blocks.filter((b) => b.id !== "c");
  const { op } = buildPaste(p, clip, { x: 0, y: 0 }, counter());
  const added =
    (op as { Batch: { ops: { AddBlock: { block: Block } }[] } }).Batch.ops[0]
      .AddBlock.block;
  assertEquals(added.name, "Load");
});

Deno.test("uniqueName", () => {
  assertEquals(uniqueName("Load", new Set()), "Load");
  assertEquals(uniqueName("Load", new Set(["Load"])), "Load 2");
  assertEquals(uniqueName("Buck 1", new Set(["Buck 1", "Buck 2"])), "Buck 3");
  assertEquals(uniqueName("12", new Set(["12"])), "12 2");
});

Deno.test("delete: blocks cascade their wires, lone wires are disconnected", () => {
  const p = project();
  // Removing b also removes w1 and w2; w1 must not be disconnected a second time.
  assertEquals(deleteOp(p, ["b"], ["w1"]), {
    Batch: { ops: [{ RemoveBlock: { id: "b" } }] },
  });
  assertEquals(deleteOp(p, [], ["w2"]), {
    Batch: { ops: [{ Disconnect: { id: "w2" } }] },
  });
  assertEquals(deleteOp(p, ["a"], ["w2"]), {
    Batch: {
      ops: [{ RemoveBlock: { id: "a" } }, { Disconnect: { id: "w2" } }],
    },
  });
  // Chart widgets are deleted with the rest of the selection.
  p.charts = [{
    id: "chart1",
    title: "",
    source: "Timeline",
    unit: "W",
    series: [],
    width: 300,
    height: 200,
  }];
  assertEquals(deleteOp(p, ["chart1", "a"], []), {
    Batch: {
      ops: [{ RemoveBlock: { id: "a" } }, {
        SetChart: { id: "chart1", chart: null, pos: null },
      }],
    },
  });
  p.charts = [];
  assertEquals(deleteOp(p, ["ghost"], ["ghost-wire"]), null);
  assertEquals(deleteOp(p, [], []), null);
  // The same wire twice is disconnected once.
  assertEquals(deleteOp(p, [], ["w1", "w1"]), {
    Batch: { ops: [{ Disconnect: { id: "w1" } }] },
  });
});
