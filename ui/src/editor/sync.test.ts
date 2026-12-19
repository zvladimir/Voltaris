import { assert, assertEquals, assertStrictEquals } from "jsr:@std/assert@1";
import type { Block, OpResult, Project } from "../ipc.ts";
import { type NodeInputs, severities, syncEdges, syncNodes } from "./sync.ts";
import type { BlockNode } from "./types.ts";

const block = (id: string, kind: Block["kind"] = "Load"): Block => ({
  id,
  kind,
  name: id,
  ports: kind === "Source"
    ? [{ name: "out", direction: "Out" }]
    : [{ name: "in", direction: "In" }],
  params: {},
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
    blocks: [block("a", "Source"), block("b")],
    wires: [{
      id: "w",
      from: { block: "a", port: "out" },
      to: { block: "b", port: "in" },
    }],
    layout: { a: { x: 0, y: 0 }, b: { x: 200, y: 0 } },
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

const inputs = (p: Project, more: Partial<NodeInputs> = {}): NodeInputs => ({
  project: p,
  result: null,
  stale: false,
  timeline: null,
  transient: null,
  pending: null,
  activeScenario: null,
  ...more,
});

Deno.test("nothing changed: the very same list comes back", () => {
  const p = project();
  const nodes = syncNodes([], inputs(p));
  assertEquals(nodes.map((n) => n.id), ["a", "b"]);
  assertStrictEquals(syncNodes(nodes, inputs(p)), nodes);
  const edges = syncEdges([], p);
  assertStrictEquals(syncEdges(edges, p), edges);
});

Deno.test("only the node whose block changed is a new object", () => {
  const p = project();
  const nodes = syncNodes([], inputs(p));
  const edited = { ...p, blocks: [p.blocks[0], { ...p.blocks[1], name: "B" }] };
  const next = syncNodes(nodes, inputs(edited));
  assertStrictEquals(next[0], nodes[0]);
  assert(next[1] !== nodes[1]);
  assertEquals((next[1] as BlockNode).data.block.name, "B");

  const moved = { ...p, layout: { ...p.layout, a: { x: 5, y: 5 } } };
  const after = syncNodes(nodes, inputs(moved));
  assertEquals(after[0].position, { x: 5, y: 5 });
  assertStrictEquals(after[1], nodes[1]);
});

Deno.test("a result changes the blocks it covers; React Flow's own state survives", () => {
  const p = project();
  const nodes = syncNodes([], inputs(p)).map((n) =>
    n.id === "b" ? { ...n, selected: true } : n
  );
  const result: OpResult = {
    blocks: {
      b: {
        v_in: 12,
        v_out: null,
        i_in: 0.1,
        i_out: null,
        p_in: 1.2,
        p_out: null,
        p_loss: null,
        eta: null,
      },
    },
    summary: { p_sources: 1.2, p_loads: 1.2, p_loss: 0, eta: 1 },
    diagnostics: [{
      severity: "Warning",
      code: "EfficiencySingleCurve",
      block: "b",
      port: null,
      values: [],
      detail: null,
    }],
    attempts: 1,
    elapsed_ms: 3,
  };
  const next = syncNodes(nodes, inputs(p, { result }));
  assertStrictEquals(next[0], nodes[0], "no result for a: unchanged");
  const b = next[1] as BlockNode;
  assertEquals(b.data.severity, "warning");
  assertEquals(b.data.result?.v_in, 12);
  assertEquals(b.selected, true);
});

Deno.test("pending selection selects the new nodes; a dragged node stays put", () => {
  const p = project();
  const nodes = syncNodes([], inputs(p));
  const added = {
    ...p,
    blocks: [...p.blocks, block("c")],
    layout: { ...p.layout, c: { x: 400, y: 0 } },
  };
  const next = syncNodes(nodes, inputs(added, { pending: "new" }));
  assertEquals(next.map((n) => [n.id, n.selected]), [
    ["a", false],
    ["b", false],
    ["c", true],
  ]);

  const dragging = next.map((n) =>
    n.id === "a" ? { ...n, dragging: true, position: { x: 50, y: 60 } } : n
  );
  const after = syncNodes(dragging, inputs(added));
  assertEquals(after[0].position, { x: 50, y: 60 });
});

Deno.test("severities keep the worst diagnostic of each block", () => {
  const d = (block: string | null, severity: "Error" | "Warning") => ({
    severity,
    code: "SimulationFailed" as const,
    block,
    port: null,
    values: [],
    detail: null,
    custom: null,
  });
  const map = severities([
    d("a", "Warning"),
    d("a", "Error"),
    d("b", "Warning"),
    d(null, "Error"),
  ]);
  assertEquals([...map], [["a", "error"], ["b", "warning"]]);
});

Deno.test("a finding or a formula problem marks its block too", () => {
  const p = project();
  const nodes = syncNodes([], inputs(p));
  const findings = [{
    severity: "Error" as const,
    code: "LimitExceeded" as const,
    block: "b",
    key: "i_in_max",
    values: [6, 5],
  }];
  const next = syncNodes(nodes, inputs(p, { findings }));
  assertEquals((next[1] as BlockNode).data.severity, "error");
  assertStrictEquals(next[0], nodes[0], "a: no finding, unchanged");

  const withFormula = syncNodes(nodes, inputs(p, {
    formulaErrors: [{ block: "a", key: "voltage", code: "Parse", detail: null }],
  }));
  assertEquals((withFormula[0] as BlockNode).data.severity, "error");
});

Deno.test("a block shorted by the active scenario is marked", () => {
  const p = {
    ...project(),
    scenarios: [{
      id: "sc",
      name: "Short",
      picks: [],
      profiles: [],
      switches: [{ block: "b", on: true, short: true }],
    }],
  };
  const nodes = syncNodes([], inputs(p, { activeScenario: "sc" }));
  assertEquals((nodes[0] as BlockNode).data.shorted, false);
  assertEquals((nodes[1] as BlockNode).data.shorted, true);
});

Deno.test("a page frame lies under the blocks and only its tab drags it", () => {
  const p = project();
  const page = { id: "pg", title: "Page 1", width: 420, height: 594 };
  const withPage = { ...p, pages: [page], layout: { ...p.layout, pg: { x: -20, y: -40 } } };
  const nodes = syncNodes([], inputs(withPage));
  assertEquals(nodes.map((n) => n.id), ["pg", "a", "b"]);
  const node = nodes[0];
  assertEquals([node.type, node.zIndex, node.dragHandle], ["page", -1, ".page-head"]);
  assertEquals([node.position, node.width, node.height], [{ x: -20, y: -40 }, 420, 594]);
  assertStrictEquals(syncNodes(nodes, inputs(withPage)), nodes);
  // editing the title makes a new node for the page only
  const renamed = { ...withPage, pages: [{ ...page, title: "Summary" }] };
  const next = syncNodes(nodes, inputs(renamed));
  assert(next[0] !== nodes[0]);
  assertStrictEquals(next[1], nodes[1]);
});
