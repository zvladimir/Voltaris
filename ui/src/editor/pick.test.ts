import { assertEquals, assertStrictEquals } from "jsr:@std/assert@1";
import { pick } from "./pick.ts";

const n = (id: string, selected = false) => ({ id, selected });

Deno.test("only what is picked is selected, the rest is cleared", () => {
  const nodes = [n("a", true), n("b")];
  const out = pick(nodes, [n("w")], { nodes: new Set(["b"]), edges: new Set() });
  assertEquals(out.nodes.map((x) => x.selected), [false, true]);
});

Deno.test("with add the old selection stays", () => {
  const out = pick([n("a", true), n("b")], [n("w", true)], {
    nodes: new Set(["b"]),
    edges: new Set(),
    add: true,
  });
  assertEquals(out.nodes.map((x) => x.selected), [true, true]);
  assertEquals(out.edges.map((x) => x.selected), [true]);
});

Deno.test("an item that does not change keeps its object", () => {
  const nodes = [n("a", true), n("b")];
  const out = pick(nodes, [], { nodes: new Set(["a"]), edges: new Set() });
  assertStrictEquals(out.nodes[0], nodes[0]);
  assertStrictEquals(out.nodes[1], nodes[1]);
});

Deno.test("all selects everything", () => {
  const out = pick([n("a"), n("b")], [n("w")], { nodes: "all", edges: "all" });
  assertEquals([...out.nodes, ...out.edges].map((x) => x.selected), [true, true, true]);
});
