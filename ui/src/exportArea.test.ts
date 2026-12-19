import { assertEquals } from "jsr:@std/assert@1";
import { exportBounds, fitScale, MARGIN, type Rect } from "./exportArea.ts";

const r = (id: string, x: number, y: number, w = 100, h = 50, type = "block"): Rect => ({ id, type, x, y, w, h });

Deno.test("the whole schematic: a box around everything but the pages, with a margin", () => {
  const nodes = [r("a", 0, 0), r("b", 300, 200), r("pg", -500, -500, 2000, 2000, "page")];
  assertEquals(exportBounds(nodes, { kind: "all" }), {
    x: -MARGIN, y: -MARGIN, w: 400 + 2 * MARGIN, h: 250 + 2 * MARGIN,
  });
  assertEquals(exportBounds([], { kind: "all" }), null);
  assertEquals(exportBounds([r("pg", 0, 0, 5, 5, "page")], { kind: "all" }), null);
});

Deno.test("a page is taken exactly as it is", () => {
  const nodes = [r("a", 0, 0), r("pg", 10, 20, 420, 594, "page")];
  assertEquals(exportBounds(nodes, { kind: "page", id: "pg" }), { x: 10, y: 20, w: 420, h: 594 });
  assertEquals(exportBounds(nodes, { kind: "page", id: "a" }), null); // not a page
  assertEquals(exportBounds(nodes, { kind: "page", id: "none" }), null);
});

Deno.test("a huge area is scaled down to what a canvas can hold", () => {
  assertEquals(fitScale({ x: 0, y: 0, w: 1000, h: 800 }, 2), 2);
  assertEquals(fitScale({ x: 0, y: 0, w: 20000, h: 800 }, 2), 0.8);
  // many pixels in both directions: the total is what limits it
  const k = fitScale({ x: 0, y: 0, w: 10000, h: 10000 }, 4);
  assertEquals(k < 1.1 && k > 1, true);
});
