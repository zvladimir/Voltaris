import { assertEquals } from "jsr:@std/assert@1";
import { junctionCorner, nearestOnPolyline } from "./junction";

Deno.test("the nearest point of a polyline is on a segment", () => {
  const line = [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 50 }];
  assertEquals(nearestOnPolyline(line, { x: 40, y: 7 }), { x: 40, y: 0 });
  assertEquals(nearestOnPolyline(line, { x: 130, y: 30 }), { x: 100, y: 30 });
});

Deno.test("the junction centre snaps to half a grid step", () => {
  assertEquals(junctionCorner({ x: 43, y: 17 }, 20), { x: 30, y: 10 });
});
