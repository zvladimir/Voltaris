import { assertEquals } from "jsr:@std/assert@1";
import { route } from "./route";

Deno.test("a wire runs to the trunk, along it and into the input", () => {
  const { points, trunkX } = route(0, 100, 200, 0);
  assertEquals(trunkX, 24);
  assertEquals(points, [
    { x: 0, y: 100 },
    { x: 24, y: 100 },
    { x: 24, y: 0 },
    { x: 200, y: 0 },
  ]);
});

Deno.test("wires that merge run at the input", () => {
  assertEquals(route(0, 100, 200, 0, true).trunkX, 176);
});

Deno.test("a bend is where the vertical run is, even beyond the input", () => {
  const { points, trunkX } = route(300, 100, 200, 0, false, 470);
  assertEquals(trunkX, 470);
  assertEquals(points[1], { x: 470, y: 100 });
  assertEquals(points[2], { x: 470, y: 0 });
});

Deno.test("a straight wire has no vertical run", () => {
  assertEquals(route(0, 50, 200, 50, false, 90).points.length, 2);
});
