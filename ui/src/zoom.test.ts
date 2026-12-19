import { assert, assertAlmostEquals, assertEquals } from "jsr:@std/assert@1";
import { pinchDeltaY, zoomRange } from "./zoom.ts";

Deno.test("fingers apart zoom in around the pointer, fingers together zoom out", () => {
  const [a, b] = zoomRange(0, 100, 0.5, -250, 0, 100); // a factor of 2^-0.5
  assertAlmostEquals(b - a, 100 * Math.pow(2, -0.5), 1e-6);
  assertAlmostEquals((a + b) / 2, 50, 1e-6);
  const [c, d] = zoomRange(25, 75, 0.5, 250, 0, 100);
  assertAlmostEquals(d - c, 50 * Math.pow(2, 0.5), 1e-6);
});

Deno.test("a pinch plays as the wheel step that zooms by the same ratio", () => {
  // the schematic zooms by 2^(-deltaY * 0.002): the same ratio comes back
  for (const ratio of [0.5, 0.9, 1.1, 2]) {
    assertAlmostEquals(Math.pow(2, -pinchDeltaY(ratio) * 0.002), ratio, 1e-9);
  }
  assert(pinchDeltaY(1.5) < 0 && pinchDeltaY(0.7) > 0);
});

Deno.test("the point under the pointer stays where it is", () => {
  const at = 0.2;
  const [a, b] = zoomRange(0, 100, at, -40, 0, 100);
  assertAlmostEquals(a + at * (b - a), 20, 1e-6);
});

Deno.test("the range never leaves the data", () => {
  const [a, b] = zoomRange(0, 100, 0.0, 600, 0, 100);
  assertEquals([a, b], [0, 100]);
  const [c, d] = zoomRange(80, 100, 1, 10, 0, 100);
  assert(c >= 0 && d <= 100 && d - c > 20);
});

Deno.test("it cannot zoom in without end, and nonsense changes nothing", () => {
  let r: [number, number] = [0, 100];
  for (let i = 0; i < 200; i++) r = zoomRange(r[0], r[1], 0.5, -600, 0, 100);
  assert(r[1] - r[0] >= 0.0099);
  assertEquals(zoomRange(5, 5, 0.5, -10, 0, 100), [5, 5]);
});
