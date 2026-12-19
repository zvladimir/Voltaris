import { assertEquals } from "jsr:@std/assert@1";
import { addPoint, movePoint, plotFloor, removePoint, roundSig, setValue, starterCurve } from "./curveEdit.ts";

const pts = [
  { iout: 0.1, eta: 0.8 },
  { iout: 1, eta: 0.9 },
  { iout: 3, eta: 0.88 },
];

Deno.test("a point stays between its neighbours and inside 1..100 %", () => {
  const a = movePoint(pts, 1, 50, 1.5, 3);
  assertEquals(a[1].iout < 3 && a[1].iout > 0.1, true);
  assertEquals(a[1].eta, 1);
  const b = movePoint(pts, 1, -5, 0, 3);
  assertEquals(b[1].iout > 0.1, true);
  assertEquals(b[1].eta, 0.01);
  // the first point cannot reach zero, the last can go up to the plot's end
  assertEquals(movePoint(pts, 0, 0, 0.8, 3)[0].iout > 0, true);
  assertEquals(movePoint(pts, 2, 10, 0.88, 5)[2].iout, 5);
});

Deno.test("an added point lands in order, and not on another point", () => {
  const a = addPoint(pts, 0.5, 0.85, 3);
  assertEquals(a.map((p) => p.iout), [0.1, 0.5, 1, 3]);
  assertEquals(addPoint(pts, 1.001, 0.5, 3), pts);
  assertEquals(addPoint(pts, 0, 0.5, 3), pts);
});

Deno.test("a curve keeps two points", () => {
  assertEquals(removePoint(pts, 1).length, 2);
  assertEquals(removePoint(removePoint(pts, 1), 0).length, 2);
});

Deno.test("typed values", () => {
  assertEquals(setValue(pts, 1, 1, "92,5", 3)![1].eta, 0.925);
  assertEquals(setValue(pts, 1, 0, "2", 3)![1].iout, 2);
  assertEquals(setValue(pts, 1, 0, "abc", 3), null);
});

Deno.test("the plot reaches down to the lowest point", () => {
  assertEquals(plotFloor(pts), 50);
  assertEquals(plotFloor([{ iout: 1, eta: 0.32 }, { iout: 2, eta: 0.9 }]), 30);
  assertEquals(roundSig(0.123456), 0.123);
  assertEquals(starterCurve(0.9, 3), [{ iout: 0.3, eta: 0.9 }, { iout: 3, eta: 0.9 }]);
});
