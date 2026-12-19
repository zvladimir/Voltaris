// Editing the points of one efficiency curve with the mouse. Points are `{ iout, eta }` (A, 0..1)
// in ascending order of `iout`; the functions return a new list and never break the order.

export type Pt = { iout: number; eta: number };

/** Round to `digits` significant digits (currents span decades: 10 mA to 100 A). */
export function roundSig(v: number, digits = 3): number {
  return v === 0 ? 0 : Number(v.toPrecision(digits));
}

const clampEta = (e: number) => Math.round(Math.min(1, Math.max(0.01, e)) * 1000) / 1000;

/** Smallest distance kept between two neighbouring points (A). */
export const minGap = (xmax: number) => xmax / 500;

/** Moves point `i` to (`x`, `y`); it stays between its neighbours. */
export function movePoint(points: Pt[], i: number, x: number, y: number, xmax: number): Pt[] {
  const gap = minGap(xmax);
  const lo = i > 0 ? points[i - 1].iout + gap : gap;
  const hi = i < points.length - 1 ? points[i + 1].iout - gap : Math.max(xmax, points[i].iout);
  const next = points.slice();
  next[i] = { iout: roundSig(Math.min(Math.max(hi, lo), Math.max(lo, x))), eta: clampEta(y) };
  return next;
}

/** Adds a point at (`x`, `y`), unless one is already (almost) there. */
export function addPoint(points: Pt[], x: number, y: number, xmax: number): Pt[] {
  if (x <= 0 || points.some((p) => Math.abs(p.iout - x) < minGap(xmax) * 2)) return points;
  return [...points, { iout: roundSig(x), eta: clampEta(y) }].sort((a, b) => a.iout - b.iout);
}

/** Removes point `i`; a curve keeps at least two points. */
export function removePoint(points: Pt[], i: number): Pt[] {
  return points.length <= 2 ? points : points.filter((_, k) => k !== i);
}

/** Sets one value of a point from typed text (`field` 0: current in A, 1: efficiency in %). */
export function setValue(points: Pt[], i: number, field: 0 | 1, text: string, xmax: number): Pt[] | null {
  const n = parseFloat(text.replace(",", "."));
  if (!Number.isFinite(n)) return null;
  return field === 0
    ? movePoint(points, i, n, points[i].eta, xmax)
    : movePoint(points, i, points[i].iout, n / 100, xmax);
}

/** The lowest efficiency the plot shows, in %, so that every point is inside (50 at the least). */
export function plotFloor(points: Pt[]): number {
  const low = Math.min(...points.map((p) => p.eta * 100));
  return low >= 50 ? 50 : Math.max(0, Math.floor(low / 10) * 10);
}

/** A first curve for a converter that has none: its flat efficiency over its current range. */
export function starterCurve(eta: number, imax: number): Pt[] {
  const e = clampEta(eta);
  return [{ iout: roundSig(imax / 10), eta: e }, { iout: roundSig(imax), eta: e }];
}
