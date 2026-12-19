import { assertEquals } from "jsr:@std/assert@1";
import type { Project } from "../ipc";
import {
  BIG_SCHEME,
  fitAll,
  pickWindow,
  viewBox,
  windowedProject,
} from "./window.ts";

/** A `side` x `side` grid of blocks 300 apart, a wire between neighbours on a row. */
function grid(side: number): Project {
  const blocks = [];
  const wires = [];
  const layout: Record<string, { x: number; y: number }> = {};
  for (let i = 0; i < side; i++) {
    for (let j = 0; j < side; j++) {
      const id = `b${i}_${j}`;
      blocks.push({ id });
      layout[id] = { x: j * 300, y: i * 300 };
      if (j > 0) {
        wires.push({
          id: `w${i}_${j}`,
          from: { block: `b${i}_${j - 1}`, port: "out" },
          to: { block: id, port: "in" },
        });
      }
    }
  }
  return { blocks, wires, layout } as unknown as Project;
}

Deno.test("the view box is the canvas in view plus a margin", () => {
  const box = viewBox({ x: 0, y: 0, zoom: 1, width: 1000, height: 500 }, 0);
  assertEquals(box, { left: 0, top: 0, right: 1000, bottom: 500 });
  const panned = viewBox({
    x: -600,
    y: -300,
    zoom: 0.5,
    width: 1000,
    height: 500,
  }, 0);
  assertEquals(panned, { left: 1200, top: 600, right: 3200, bottom: 1600 });
});

Deno.test("a zoomed-in view takes only the blocks in it", () => {
  const p = grid(100);
  const w = pickWindow(p, { x: 0, y: 0, zoom: 1, width: 900, height: 600 });
  assertEquals(w.overview, false);
  // Roughly 4 x 3 blocks and the margin around them: a handful, never the 10000.
  assertEquals(w.ids.size < 60 && w.ids.has("b0_0"), true, `${w.ids.size}`);
  assertEquals(w.ids.has("b99_99"), false);
  const sub = windowedProject(p, w.ids);
  assertEquals(sub.blocks.length, w.ids.size);
  // A wire stays only when both its ends do.
  assertEquals(
    sub.wires.every((x) => w.ids.has(x.from.block) && w.ids.has(x.to.block)),
    true,
  );
});

Deno.test("too many blocks in view is the overview", () => {
  const p = grid(100);
  const w = pickWindow(p, { x: 0, y: 0, zoom: 0.05, width: 1500, height: 900 });
  assertEquals(w.overview, true);
  assertEquals(w.ids.size, 0);
  assertEquals(w.inView > 1200, true);
});

Deno.test("fit all puts the whole scheme in the canvas", () => {
  const p = grid(100);
  const v = fitAll(p, 1500, 900);
  const w = pickWindow(p, { ...v, width: 1500, height: 900 }, 1_000_000);
  assertEquals(w.inView, 10000);
  // Small scheme: not zoomed in past 1.
  assertEquals(fitAll(grid(2), 1500, 900).zoom, 1);
  assertEquals(BIG_SCHEME > 100 && BIG_SCHEME < 1000, true);
});
