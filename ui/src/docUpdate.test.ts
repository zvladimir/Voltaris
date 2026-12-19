import { assert, assertEquals, assertStrictEquals } from "jsr:@std/assert@1";
import type { DocPatch, ProjectPatch } from "./bindings.ts";
import { applyUpdate, upsert } from "./docUpdate.ts";
import type { Block, DocState, Project } from "./ipc.ts";

const block = (id: string, name = id): Block => ({
  id,
  kind: "Load",
  name,
  ports: [{ name: "in", direction: "In" }],
  params: { power: 1 },
  curves: [],
  formulas: {},
  limits: {},
  limit_formulas: {},
  diode_points: [],
  ranges: {},
  component: null,
  profile: null,
  custom: null,
  geometry: null,
  group: null,
  twin: null,
  enabled: true,
});

function project(): Project {
  return {
    name: "P",
    blocks: [block("a"), block("c")],
    wires: [],
    layout: { a: { x: 0, y: 0 }, c: { x: 10, y: 0 } },
    variables: [],
    scenarios: [],
    components: [],
    profiles: [],
    charts: [],
    tables: [],
    texts: [],
    pages: [],
    groups: [],
  };
}

function state(seq = 1): DocState {
  return {
    project: project(),
    can_undo: false,
    can_redo: false,
    path: null,
    dirty: false,
    result: null,
    findings: [],
    active_scenario: null,
    formula_values: {},
    variable_values: {},
    formula_errors: [],
    result_stale: false,
    runs: [],
    model_hash: "h0",
    suggested_horizon: null,
    seq,
  };
}

const noChange: ProjectPatch = {
  blocks: [],
  removed_blocks: [],
  wires: [],
  removed_wires: [],
  layout: [],
  removed_layout: [],
  variables: null,
  scenarios: null,
  components: null,
  profiles: null,
  charts: null,
  tables: null,
  texts: null,
    pages: null,
  groups: null,
};

function patch(base: number, project: Partial<ProjectPatch> = {}): DocPatch {
  return {
    base,
    seq: base + 1,
    project: { ...noChange, ...project },
    can_undo: true,
    can_redo: false,
    path: null,
    dirty: true,
    active_scenario: null,
    result_stale: true,
    runs: [],
    model_hash: "h1",
    suggested_horizon: null,
    result: null,
    formulas: null,
  };
}

Deno.test("a whole state replaces whatever was there", () => {
  const full = state(7);
  assertStrictEquals(applyUpdate(null, { Full: full }), full);
  assertStrictEquals(applyUpdate(state(3), { Full: full }), full);
});

Deno.test("a patch must follow the state; late ones are dropped, gaps resync", () => {
  assertEquals(applyUpdate(null, { Patch: patch(1) }), "resync");
  assertEquals(applyUpdate(state(5), { Patch: patch(7) }), "resync");
  assertEquals(applyUpdate(state(5), { Patch: patch(3) }), "stale");
});

Deno.test("a patch changes what it names and keeps everything else as it was", () => {
  const before = state(1);
  const moved = applyUpdate(before, {
    Patch: patch(1, { layout: [["c", { x: 20, y: 5 }]] }),
  });
  assert(typeof moved === "object");
  assertEquals(moved.seq, 2);
  assertEquals(moved.project.layout.c, { x: 20, y: 5 });
  assertEquals(
    before.project.layout.c,
    { x: 10, y: 0 },
    "the old state is not touched",
  );
  // Untouched parts are the very same objects.
  assertStrictEquals(moved.project.blocks, before.project.blocks);
  assertStrictEquals(moved.project.wires, before.project.wires);
  assertStrictEquals(moved.project.variables, before.project.variables);
  assertEquals(moved.model_hash, "h1");
  assertStrictEquals(
    moved.result,
    before.result,
    "no result in the patch: kept",
  );

  const renamed = applyUpdate(moved, {
    Patch: patch(2, { blocks: [block("c", "Renamed")], removed_blocks: ["a"] }),
  });
  assert(typeof renamed === "object");
  assertEquals(renamed.project.blocks.map((b) => b.name), ["Renamed"]);
  assertStrictEquals(renamed.project.layout, moved.project.layout);
});

Deno.test("results and formula values come only when the patch has them", () => {
  const p = patch(1);
  p.formulas = {
    values: { a: { power: 2 } },
    variable_values: { vbat: 12 },
    errors: [],
  };
  p.result = { result: null, findings: [] };
  const next = applyUpdate(
    { ...state(1), formula_values: { a: { power: 1 } } },
    {
      Patch: p,
    },
  );
  assert(typeof next === "object");
  assertEquals(next.formula_values, { a: { power: 2 } });
  assertEquals(next.variable_values, { vbat: 12 });
  assertEquals(next.result, null);
});

Deno.test("upsert keeps the list sorted by id and leaves it alone without changes", () => {
  const list = [block("a"), block("c"), block("e")];
  assertStrictEquals(upsert(list, [], []), list);
  const out = upsert(list, [block("d"), block("0"), block("c", "C2")], ["e"]);
  assertEquals(out.map((b) => b.id), ["0", "a", "c", "d"]);
  assertEquals(out[2].name, "C2");
  assertStrictEquals(out[1], list[0], "an untouched block keeps its identity");
  assertEquals(
    list.map((b) => b.id),
    ["a", "c", "e"],
    "the old list is not changed",
  );
});

Deno.test("a field the core adds later is carried without an edit here", () => {
  const extended = {
    ...patch(1, { ...({ notes: [{ id: "n" }] } as object) }),
    unit_system: "SI",
  } as unknown as DocPatch;
  const next = applyUpdate(state(1), { Patch: extended });
  assert(typeof next === "object");
  assertEquals((next as unknown as { unit_system: string }).unit_system, "SI");
  assertEquals(
    (next.project as unknown as { notes: unknown }).notes,
    [{ id: "n" }],
  );
  assertEquals(next.can_undo, true);
});
