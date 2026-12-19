import { assertEquals } from "jsr:@std/assert@1";
import { type Box, carriedPositions, insidePage } from "./pageCarry.ts";

const page: Box = { id: "p", type: "page", x: 0, y: 0, w: 400, h: 300 };
const node = (id: string, x: number, y: number, type = "block"): Box => ({ id, type, x, y, w: 160, h: 80 });

Deno.test("what is mostly on the sheet goes with it", () => {
  const nodes = [
    node("in", 20, 20),
    node("edge", 300, 100), // middle at x = 380: inside
    node("half", 340, 100), // middle at x = 420: outside
    node("out", 600, 20),
    node("below", 20, 290), // middle at y = 330: outside
    node("chart", 100, 150, "chart"),
    { ...page, id: "q" }, // another page is never carried
  ];
  assertEquals(insidePage(page, nodes), ["in", "edge", "chart"]);
});

Deno.test("a page does not carry itself", () => {
  assertEquals(insidePage(page, [page]), []);
});

Deno.test("carried items move by the shift of the page", () => {
  const carry = { from: { x: 10, y: 20 }, items: [{ id: "a", at: { x: 15, y: 25 } }] };
  assertEquals(carriedPositions(carry, { x: 110, y: 20 }), [{ id: "a", pos: { x: 115, y: 25 } }]);
});
