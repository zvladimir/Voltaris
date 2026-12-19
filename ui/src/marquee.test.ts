import { assert, assertEquals } from "jsr:@std/assert@1";
import {
  polylineHitsRect,
  rectFrom,
  rectsIntersect,
  segmentHitsRect,
} from "./marquee.ts";

const R = { left: 10, top: 10, right: 50, bottom: 40 };

Deno.test("rectFrom works in any drag direction", () => {
  assertEquals(rectFrom({ x: 50, y: 40 }, { x: 10, y: 10 }), R);
  assertEquals(rectFrom({ x: 10, y: 40 }, { x: 50, y: 10 }), R);
});

Deno.test("rectangles that overlap or touch intersect", () => {
  assert(rectsIntersect(R, { left: 40, top: 30, right: 80, bottom: 90 }));
  assert(rectsIntersect(R, { left: 50, top: 0, right: 60, bottom: 10 })); // corner touch
  assert(rectsIntersect(R, { left: 0, top: 0, right: 100, bottom: 100 })); // contains
  assert(!rectsIntersect(R, { left: 51, top: 10, right: 60, bottom: 40 }));
  assert(!rectsIntersect(R, { left: 10, top: 41, right: 50, bottom: 60 }));
});

Deno.test("segments: crossing, inside, outside, touching, parallel", () => {
  assert(segmentHitsRect({ x: 0, y: 25 }, { x: 100, y: 25 }, R)); // straight through
  assert(segmentHitsRect({ x: 20, y: 20 }, { x: 30, y: 30 }, R)); // fully inside
  assert(segmentHitsRect({ x: 0, y: 0 }, { x: 20, y: 20 }, R)); // enters
  assert(segmentHitsRect({ x: 50, y: 0 }, { x: 50, y: 100 }, R)); // runs along the right edge
  assert(!segmentHitsRect({ x: 0, y: 0 }, { x: 100, y: 5 }, R)); // passes above
  assert(!segmentHitsRect({ x: 0, y: 50 }, { x: 100, y: 50 }, R)); // parallel below
  assert(!segmentHitsRect({ x: 60, y: 0 }, { x: 60, y: 100 }, R)); // parallel right
  assert(!segmentHitsRect({ x: 0, y: 0 }, { x: 5, y: 100 }, R)); // diagonal that misses
});

Deno.test("a wire shaped like an L is hit through either leg", () => {
  const wire = [{ x: 0, y: 100 }, { x: 30, y: 100 }, { x: 30, y: 200 }, {
    x: 90,
    y: 200,
  }];
  assert(
    polylineHitsRect(wire, { left: 20, top: 150, right: 40, bottom: 160 }),
  ); // vertical leg
  assert(
    polylineHitsRect(wire, { left: 60, top: 190, right: 70, bottom: 210 }),
  ); // last leg
  assert(
    !polylineHitsRect(wire, { left: 40, top: 110, right: 80, bottom: 180 }),
  ); // in the corner's hollow
  assert(polylineHitsRect([{ x: 20, y: 20 }], R));
  assert(!polylineHitsRect([], R));
});
