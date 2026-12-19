import { assertEquals } from "jsr:@std/assert@1";
import {
  buildPath,
  crossingsIn,
  crossingsOf,
  indexVerticals,
  junctionDots,
  ownedParts,
  simplify,
  type WireShape,
} from "./wires.ts";

Deno.test("simplify keeps only the corners", () => {
  assertEquals(
    simplify([
      { x: 0, y: 0 },
      { x: 20, y: 0 },
      { x: 24, y: 0 },
      { x: 24, y: 0 },
      { x: 24, y: 50 },
      { x: 80, y: 50 },
      { x: 100, y: 50 },
    ]),
    [
      { x: 0, y: 0 },
      { x: 24, y: 0 },
      { x: 24, y: 50 },
      { x: 100, y: 50 },
    ],
  );
});

Deno.test("a shared trunk is drawn by one wire, the branches by the others", () => {
  const parts = ownedParts([
    {
      id: "w1",
      a: "S/out",
      b: "L1/in",
      points: [
        { x: 0, y: 0 },
        { x: 24, y: 0 },
        { x: 24, y: 10 },
        { x: 100, y: 10 },
      ],
    },
    {
      id: "w2",
      a: "S/out",
      b: "L2/in",
      points: [
        { x: 0, y: 0 },
        { x: 24, y: 0 },
        { x: 24, y: -10 },
        { x: 100, y: -10 },
      ],
    },
  ]);
  // w1 keeps the source stub and its branch; w2 only its own branch from the trunk.
  assertEquals(parts.get("w1"), [[
    { x: 0, y: 0 },
    { x: 24, y: 0 },
    { x: 24, y: 10 },
    { x: 100, y: 10 },
  ]]);
  assertEquals(parts.get("w2"), [[
    { x: 24, y: 0 },
    { x: 24, y: -10 },
    { x: 100, y: -10 },
  ]]);
});

const flat = (y: number, net = "a") => ({
  net,
  points: [{ x: 0, y }, { x: 100, y }],
});
const vert = (x: number, net = "b") => ({
  net,
  points: [{ x, y: -20 }, { x, y: 20 }],
});

Deno.test("a horizontal run hops over a vertical run of another net", () => {
  const self = flat(0);
  const c = crossingsOf(self, [vert(50)]);
  assertEquals(c.get(0), [50]);
  assertEquals(
    buildPath(self.points, { radius: 0, crossing: "hop", hop: 5 }, c),
    "M0 0 L45 0 A5 5 0 0 1 55 0 L100 0",
  );
  assertEquals(
    buildPath(self.points, { radius: 0, crossing: "gap", hop: 5 }, c),
    "M0 0 L45 0 M55 0 L100 0",
  );
  assertEquals(
    buildPath(self.points, { radius: 0, crossing: "none", hop: 5 }, c),
    "M0 0 L100 0",
  );
});

Deno.test("wires of one net never hop, and ends / T-junctions are not crossings", () => {
  assertEquals(crossingsOf(flat(0), [vert(50, "a")]).size, 0);
  assertEquals(crossingsOf(flat(0), [vert(0)]).size, 0);
  const t = { net: "b", points: [{ x: 50, y: 0 }, { x: 50, y: 30 }] };
  assertEquals(crossingsOf(flat(0), [t]).size, 0);
});

Deno.test("right-to-left runs bump upwards too", () => {
  const self = { net: "a", points: [{ x: 100, y: 0 }, { x: 0, y: 0 }] };
  const c = crossingsOf(self, [vert(50)]);
  assertEquals(
    buildPath(self.points, { radius: 0, crossing: "hop", hop: 5 }, c),
    "M100 0 L55 0 A5 5 0 0 0 45 0 L0 0",
  );
});

Deno.test("rounded corners are limited by half the shorter run", () => {
  const pts = [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 40 }];
  assertEquals(
    buildPath(pts, { radius: 8, crossing: "none", hop: 5 }),
    "M0 0 L5 0 Q10 0 10 5 L10 40",
  );
});

Deno.test("the vertical index finds the same crossings as checking every wire", () => {
  let seed = 7;
  const rand = (n: number) => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    // The low bits of this generator repeat quickly; the high ones do not.
    return Math.floor(seed / 65536) % n;
  };
  // Orthogonal polylines on a coarse grid, so that runs line up, touch and cross often.
  const wire = (net: string): WireShape => {
    const points = [{ x: rand(40) * 10, y: rand(40) * 10 }];
    for (let i = 0; i < 1 + rand(4); i++) {
      const last = points[points.length - 1];
      points.push(
        i % 2 === 0
          ? { x: rand(40) * 10, y: last.y }
          : { x: last.x, y: rand(40) * 10 },
      );
    }
    return { net, points };
  };
  let crossings = 0;
  for (let round = 0; round < 200; round++) {
    const shapes = Array.from(
      { length: 2 + rand(30) },
      () => wire(`n${rand(6)}`),
    );
    const index = indexVerticals(shapes);
    for (const [i, self] of shapes.entries()) {
      const others = shapes.filter((_, j) => j !== i);
      const found = crossingsIn(self, index);
      assertEquals(found, crossingsOf(self, others));
      crossings += found.size;
    }
  }
  assertEquals(crossings > 100, true, `only ${crossings} runs with crossings`);
});

// Wires as `route` draws them: out to the trunk, along it, then to the input.
const wireVia = (
  id: string,
  a: string,
  b: string,
  sx: number,
  sy: number,
  trunk: number,
  tx: number,
  ty: number,
) => ({
  id,
  a,
  b,
  points: [
    { x: sx, y: sy },
    { x: trunk, y: sy },
    { x: trunk, y: ty },
    { x: tx, y: ty },
  ],
});

Deno.test("wires that branch from one output get one dot at the trunk", () => {
  const dots = junctionDots([
    wireVia("1", "s/out", "a/in", 0, 100, 24, 100, 0),
    wireVia("2", "s/out", "b/in", 0, 100, 24, 100, 100),
    wireVia("3", "s/out", "c/in", 0, 100, 24, 100, 200),
  ]);
  assertEquals([...dots.values()].flat(), [{ x: 24, y: 100 }]);
});

Deno.test("a plain bend of wires sharing a trunk gets no dot", () => {
  // Both loads are above the source: the trunk only turns there, it does not branch.
  const dots = junctionDots([
    wireVia("1", "s/out", "a/in", 0, 100, 24, 100, 0),
    wireVia("2", "s/out", "b/in", 0, 100, 24, 100, 50),
  ]);
  assertEquals([...dots.values()].flat(), [{ x: 24, y: 50 }]);
});

Deno.test("a wire moved away leaves the other dots where they were", () => {
  const dots = junctionDots([
    wireVia("1", "s/out", "a/in", 0, 100, 24, 100, 0),
    wireVia("2", "s/out", "b/in", 0, 100, 24, 100, 200),
    // Moved right: its run passes through the corner of the other two.
    wireVia("3", "s/out", "c/in", 0, 100, 60, 100, 300),
  ]);
  assertEquals([...dots.values()].flat(), [{ x: 24, y: 100 }]);
});

Deno.test("two wires that only merge at an input get a dot where they meet", () => {
  const dots = junctionDots([
    wireVia("1", "s/out", "l/in", 0, 0, 24, 200, 100),
    wireVia("2", "t/out", "l/in", 0, 200, 40, 200, 100),
  ]);
  // Both end on the input; the shorter run joins the other where they meet.
  assertEquals([...dots.values()].flat().length, 1);
  assertEquals([...dots.values()].flat()[0].y, 100);
});

Deno.test("wires of different nets that cross get no dot", () => {
  const dots = junctionDots([
    { id: "1", a: "a/out", b: "b/in", points: [{ x: 0, y: 50 }, { x: 100, y: 50 }] },
    {
      id: "2",
      a: "c/out",
      b: "d/in",
      points: [{ x: 50, y: 0 }, { x: 50, y: 100 }],
    },
  ]);
  assertEquals(dots.size, 0);
});
