// Geometry for selecting with a rectangle ("marquee"): which blocks and which wires it touches.
export type Point = { x: number; y: number };
export type Rect = { left: number; top: number; right: number; bottom: number };

/** The rectangle spanned by two corner points, in any drag direction. */
export function rectFrom(a: Point, b: Point): Rect {
  return {
    left: Math.min(a.x, b.x),
    top: Math.min(a.y, b.y),
    right: Math.max(a.x, b.x),
    bottom: Math.max(a.y, b.y),
  };
}

/** True when the rectangles overlap or touch ("crossing" selection: touching is enough). */
export function rectsIntersect(a: Rect, b: Rect): boolean {
  return a.left <= b.right && b.left <= a.right && a.top <= b.bottom &&
    b.top <= a.bottom;
}

/** Liang-Barsky: does the segment p-q pass through the rectangle (inside counts)? */
export function segmentHitsRect(p: Point, q: Point, r: Rect): boolean {
  let t0 = 0;
  let t1 = 1;
  const dx = q.x - p.x;
  const dy = q.y - p.y;
  // For each side: p_i * t <= q_i
  const sides: [number, number][] = [
    [-dx, p.x - r.left],
    [dx, r.right - p.x],
    [-dy, p.y - r.top],
    [dy, r.bottom - p.y],
  ];
  for (const [pi, qi] of sides) {
    if (pi === 0) {
      if (qi < 0) return false; // parallel to this side and outside it
    } else {
      const t = qi / pi;
      if (pi < 0) t0 = Math.max(t0, t);
      else t1 = Math.min(t1, t);
      if (t0 > t1) return false;
    }
  }
  return true;
}

/** True when any part of the polyline passes through the rectangle. */
export function polylineHitsRect(points: Point[], r: Rect): boolean {
  if (points.length === 1) {
    const [p] = points;
    return p.x >= r.left && p.x <= r.right && p.y >= r.top && p.y <= r.bottom;
  }
  return points.some((p, i) => i > 0 && segmentHitsRect(points[i - 1], p, r));
}
