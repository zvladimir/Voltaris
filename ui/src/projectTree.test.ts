import { assertEquals } from "jsr:@std/assert@1";
import {
  buildTree,
  countBlocks,
  filterTree,
  type TreeNode,
} from "./projectTree.ts";

type B = { id: string; name: string; kind: string };
const block = (id: string, kind = "Load"): B => ({ id, name: id, kind });
const wire = (from: string, to: string) => ({
  id: `${from}-${to}`,
  from: { block: from, port: "out" },
  to: { block: to, port: "in" },
});
const project = (
  blocks: B[],
  wires: ReturnType<typeof wire>[],
  layout: Record<string, { x: number; y: number }> = {},
) => // deno-lint-ignore no-explicit-any
({ blocks, wires, layout } as any);

const shape = (n: TreeNode): string =>
  n.children.length === 0
    ? (n.link ? `~${n.id}` : n.id)
    : `${n.id}(${n.children.map(shape).join(" ")})`;

Deno.test("the tree follows the wires: a block holds what it feeds", () => {
  const p = project(
    [
      block("bat", "Source"),
      block("buck", "Converter"),
      block("boost", "Converter"),
      block("mcu"),
      block("motor"),
    ],
    [
      wire("bat", "buck"),
      wire("bat", "boost"),
      wire("buck", "mcu"),
      wire("boost", "motor"),
    ],
    {
      bat: { x: 0, y: 100 },
      buck: { x: 200, y: 0 },
      boost: { x: 200, y: 200 },
      mcu: { x: 400, y: 0 },
      motor: { x: 400, y: 200 },
    },
  );
  assertEquals(buildTree(p).map(shape), ["bat(buck(mcu) boost(motor))"]);
});

Deno.test("children are ordered by position on the schematic", () => {
  const p = project(
    [block("s", "Source"), block("a"), block("b")],
    [wire("s", "a"), wire("s", "b")],
    { s: { x: 0, y: 0 }, a: { x: 100, y: 300 }, b: { x: 100, y: 50 } },
  );
  assertEquals(buildTree(p).map(shape), ["s(b a)"]);
});

Deno.test("a block fed by two blocks is listed once and linked under the other", () => {
  const p = project(
    [block("s1", "Source"), block("s2", "Source"), block("tele")],
    [wire("s1", "tele"), wire("s2", "tele")],
    { s1: { x: 0, y: 0 }, s2: { x: 0, y: 100 }, tele: { x: 200, y: 50 } },
  );
  const tree = buildTree(p);
  assertEquals(tree.map(shape), ["s1(tele)", "s2(~tele)"]);
  assertEquals(countBlocks(tree), 3);
});

Deno.test("a loop of wires does not hang the walk and loses no block", () => {
  const p = project([block("a", "Converter"), block("b", "Converter")], [
    wire("a", "b"),
    wire("b", "a"),
  ]);
  const tree = buildTree(p);
  assertEquals(countBlocks(tree), 2);
});

Deno.test("blocks that are not wired are roots", () => {
  const p = project([block("x"), block("y")], [], {
    x: { x: 0, y: 0 },
    y: { x: 0, y: 10 },
  });
  assertEquals(buildTree(p).map(shape), ["x", "y"]);
});

Deno.test("the filter keeps the hits and the way to them", () => {
  const p = project(
    [
      block("bat", "Source"),
      block("buck", "Converter"),
      block("mcu"),
      block("motor"),
    ],
    [wire("bat", "buck"), wire("buck", "mcu"), wire("bat", "motor")],
    {
      bat: { x: 0, y: 0 },
      buck: { x: 1, y: 0 },
      mcu: { x: 2, y: 0 },
      motor: { x: 1, y: 9 },
    },
  );
  assertEquals(filterTree(buildTree(p), "mcu").map(shape), ["bat(buck(mcu))"]);
  assertEquals(
    filterTree(buildTree(p), "").map(shape),
    buildTree(p).map(shape),
  );
  assertEquals(filterTree(buildTree(p), "zzz"), []);
});
