// A junction is a point where wires meet. The op that splits a wire at one comes from the core
// (`planSplitWire`); this file knows only where on the screen it goes.

import type { Pos } from "./bindings";
import type { Point } from "./marquee";

/** The point of a polyline nearest to `p`. */
export function nearestOnPolyline(points: Point[], p: Point): Point {
  let best = points[0];
  let bestD = Infinity;
  for (let i = 0; i + 1 < points.length; i++) {
    const a = points[i];
    const b = points[i + 1];
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const len2 = dx * dx + dy * dy;
    const t = len2 === 0
      ? 0
      : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
    const q = { x: a.x + t * dx, y: a.y + t * dy };
    const d = (q.x - p.x) ** 2 + (q.y - p.y) ** 2;
    if (d < bestD) {
      bestD = d;
      best = q;
    }
  }
  return best;
}

/** The top-left corner of a junction block (a `gap` square) whose centre is the grid point nearest to `centre`. */
export function junctionCorner(centre: Point, gap: number): Pos {
  const step = gap;
  const snap = (v: number) => Math.round(v / step) * step;
  return { x: snap(centre.x) - gap / 2, y: snap(centre.y) - gap / 2 };
}
