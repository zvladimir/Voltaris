// Wire geometry: polylines of orthogonal wires, and the SVG path drawn from them
// (square or rounded corners, hops or gaps where wires of different nets cross).

export type Point = { x: number; y: number };
export type Crossing = "none" | "hop" | "gap";
export type WireShape = { net: string; points: Point[] };
export type PathOptions = {
  /** Corner radius in px; 0 for square corners. */
  radius: number;
  crossing: Crossing;
  /** Radius of a hop / half-width of a gap in px. */
  hop: number;
};

const EPS = 0.5;

/** Drops repeated points and points in the middle of a straight run. */
export function simplify(points: Point[]): Point[] {
  const out: Point[] = [];
  for (const p of points) {
    const last = out[out.length - 1];
    if (
      last && Math.abs(last.x - p.x) < 0.01 && Math.abs(last.y - p.y) < 0.01
    ) {
      continue;
    }
    const prev = out[out.length - 2];
    if (
      prev && last &&
      ((Math.abs(prev.x - last.x) < 0.01 && Math.abs(last.x - p.x) < 0.01) ||
        (Math.abs(prev.y - last.y) < 0.01 && Math.abs(last.y - p.y) < 0.01))
    ) {
      out[out.length - 1] = p;
      continue;
    }
    out.push(p);
  }
  return out;
}

/** Where horizontal runs of `self` cross vertical runs of wires of other nets. */
export function crossingsOf(
  self: WireShape,
  others: readonly WireShape[],
): Map<number, number[]> {
  const found = new Map<number, number[]>();
  for (let i = 0; i + 1 < self.points.length; i++) {
    const a = self.points[i];
    const b = self.points[i + 1];
    if (Math.abs(a.y - b.y) > 0.01) continue; // only horizontal runs hop
    const lo = Math.min(a.x, b.x);
    const hi = Math.max(a.x, b.x);
    const xs: number[] = [];
    for (const o of others) {
      if (o.net === self.net) continue;
      for (let j = 0; j + 1 < o.points.length; j++) {
        const c = o.points[j];
        const d = o.points[j + 1];
        if (Math.abs(c.x - d.x) > 0.01) continue;
        const x = c.x;
        const vlo = Math.min(c.y, d.y);
        const vhi = Math.max(c.y, d.y);
        if (
          x > lo + EPS && x < hi - EPS && a.y > vlo + EPS && a.y < vhi - EPS
        ) {
          xs.push(x);
        }
      }
    }
    if (xs.length) found.set(i, xs.sort((p, q) => p - q));
  }
  return found;
}

/** A vertical run of a wire. */
type Vertical = { x: number; lo: number; hi: number; net: string };

/** Vertical runs of many wires sorted by x, to find crossings without looking at every wire. */
export type VerticalIndex = readonly Vertical[];

export function indexVerticals(shapes: Iterable<WireShape>): VerticalIndex {
  const out: Vertical[] = [];
  for (const s of shapes) {
    for (let j = 0; j + 1 < s.points.length; j++) {
      const c = s.points[j];
      const d = s.points[j + 1];
      if (Math.abs(c.x - d.x) > 0.01) continue;
      out.push({
        x: c.x,
        lo: Math.min(c.y, d.y),
        hi: Math.max(c.y, d.y),
        net: s.net,
      });
    }
  }
  return out.sort((a, b) => a.x - b.x);
}

/** First index in `index` with `x > bound`. */
function firstAbove(index: VerticalIndex, bound: number): number {
  let lo = 0;
  let hi = index.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (index[mid].x <= bound) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/**
 * Same as {@link crossingsOf} against the wires in `index`: a binary search finds the vertical
 * runs within each horizontal run, so a wire costs about its own size, not the whole scheme.
 */
export function crossingsIn(
  self: WireShape,
  index: VerticalIndex,
): Map<number, number[]> {
  const found = new Map<number, number[]>();
  for (let i = 0; i + 1 < self.points.length; i++) {
    const a = self.points[i];
    const b = self.points[i + 1];
    if (Math.abs(a.y - b.y) > 0.01) continue; // only horizontal runs hop
    const lo = Math.min(a.x, b.x);
    const hi = Math.max(a.x, b.x);
    const xs: number[] = [];
    for (let k = firstAbove(index, lo + EPS); k < index.length; k++) {
      const v = index[k];
      if (v.x >= hi - EPS) break;
      if (v.net !== self.net && a.y > v.lo + EPS && a.y < v.hi - EPS) {
        xs.push(v.x);
      }
    }
    if (xs.length) found.set(i, xs);
  }
  return found;
}

const f = (n: number) => Math.round(n * 100) / 100;

/** SVG path of a polyline with the requested corners and crossings. */
export function buildPath(
  points: readonly Point[],
  opts: PathOptions,
  crossings: Map<number, number[]> = new Map(),
): string {
  if (points.length < 2) return "";
  const n = points.length;
  const len = (i: number) =>
    Math.hypot(points[i + 1].x - points[i].x, points[i + 1].y - points[i].y);
  // Corner radius at vertex i (1..n-2), limited by half of both runs.
  const cr = (i: number) =>
    i <= 0 || i >= n - 1
      ? 0
      : Math.max(0, Math.min(opts.radius, len(i - 1) / 2, len(i) / 2));
  const unit = (i: number): Point => {
    const l = len(i) || 1;
    return {
      x: (points[i + 1].x - points[i].x) / l,
      y: (points[i + 1].y - points[i].y) / l,
    };
  };

  let d = `M${f(points[0].x)} ${f(points[0].y)}`;
  let pen = points[0];
  const lineTo = (p: Point) => {
    if (Math.abs(p.x - pen.x) > 0.005 || Math.abs(p.y - pen.y) > 0.005) {
      d += ` L${f(p.x)} ${f(p.y)}`;
    }
    pen = p;
  };
  for (let i = 0; i < n - 1; i++) {
    const u = unit(i);
    const rs = cr(i);
    const re = cr(i + 1);
    const a = { x: points[i].x + u.x * rs, y: points[i].y + u.y * rs };
    const b = { x: points[i + 1].x - u.x * re, y: points[i + 1].y - u.y * re };
    lineTo(a);
    const dir = Math.sign(u.x);
    const xs = opts.crossing === "none" || dir === 0
      ? []
      : (crossings.get(i) ?? []).filter((x) =>
        (x - a.x) * dir > opts.hop + EPS && (b.x - x) * dir > opts.hop + EPS
      );
    if (dir < 0) xs.reverse();
    let last: number | null = null;
    for (const x of xs) {
      // two crossings closer than a hop would merge into one blob: leave the second flat
      if (last !== null && (x - last) * dir < 2 * opts.hop + 1) continue;
      last = x;
      const y = a.y;
      lineTo({ x: x - dir * opts.hop, y });
      const after = { x: x + dir * opts.hop, y };
      d += opts.crossing === "hop"
        ? ` A${f(opts.hop)} ${f(opts.hop)} 0 0 ${dir > 0 ? 1 : 0} ${
          f(after.x)
        } ${f(y)}`
        : ` M${f(after.x)} ${f(y)}`;
      pen = after;
    }
    lineTo(b);
    if (re > 0) {
      const v = points[i + 1];
      const w = unit(i + 1);
      pen = { x: v.x + w.x * re, y: v.y + w.y * re };
      d += ` Q${f(v.x)} ${f(v.y)} ${f(pen.x)} ${f(pen.y)}`;
    }
  }
  return d;
}

/** A wire for [`ownedParts`]: its id, the ports it joins and its corners. */
export type OwnedWire = { id: string; a: string; b: string; points: Point[] };

/**
 * The part of each wire to draw: of every collinear run shared by wires of one net, each piece
 * belongs to one wire only (the smallest id). The drawn lines of a net are then its tree, without
 * the same trunk over and over. Corners of one wire are joined back into one polyline.
 */
export function ownedParts(wires: readonly OwnedWire[]): Map<string, Point[][]> {
  // Wires that share a port are one net, as in junctionDots.
  const parent = new Map<string, string>();
  const find = (k: string): string => {
    let r = k;
    while ((parent.get(r) ?? r) !== r) r = parent.get(r) ?? r;
    parent.set(k, r);
    return r;
  };
  for (const w of wires) parent.set(find(w.a), find(w.b));

  type Run = { id: string; lo: number; hi: number };
  // Collinear runs of one net: key is the direction, the net and the fixed coordinate.
  const lines = new Map<string, Run[]>();
  for (const w of wires) {
    const net = find(w.a);
    for (let i = 0; i + 1 < w.points.length; i++) {
      const p = w.points[i];
      const q = w.points[i + 1];
      const vertical = Math.abs(p.x - q.x) < 0.01;
      const [lo, hi] = vertical
        ? [Math.min(p.y, q.y), Math.max(p.y, q.y)]
        : [Math.min(p.x, q.x), Math.max(p.x, q.x)];
      if (hi - lo < 0.01) continue;
      const key = `${vertical ? "V" : "H"}|${net}|${vertical ? p.x : p.y}`;
      const list = lines.get(key);
      if (list) list.push({ id: w.id, lo, hi });
      else lines.set(key, [{ id: w.id, lo, hi }]);
    }
  }

  // Every elementary interval of a line goes to the smallest id that covers it. A sweep over the
  // cuts keeps the covering runs at hand, so a long trunk with many branches stays cheap.
  type Part = { vertical: boolean; at: number; lo: number; hi: number };
  const owned = new Map<string, Part[]>();
  for (const [key, runs] of lines) {
    const [dir, , at] = key.split("|");
    const cuts = [...new Set(runs.flatMap((r) => [r.lo, r.hi]))].sort((a, b) =>
      a - b
    );
    const byCut = (which: "lo" | "hi") => {
      const map = new Map<number, string[]>();
      for (const r of runs) {
        const list = map.get(r[which]);
        if (list) list.push(r.id);
        else map.set(r[which], [r.id]);
      }
      return map;
    };
    const starts = byCut("lo");
    const ends = byCut("hi");
    const active = new Map<string, number>();
    let min: string | null = null;
    const add = (id: string) => {
      active.set(id, (active.get(id) ?? 0) + 1);
      if (min === null || id < min) min = id;
    };
    const drop = (id: string) => {
      const n = (active.get(id) ?? 1) - 1;
      if (n > 0) active.set(id, n);
      else {
        active.delete(id);
        if (min === id) min = null;
      }
    };
    for (let i = 0; i + 1 < cuts.length; i++) {
      for (const id of ends.get(cuts[i]) ?? []) drop(id);
      for (const id of starts.get(cuts[i]) ?? []) add(id);
      const [lo, hi] = [cuts[i], cuts[i + 1]];
      if (hi - lo < 0.01) continue;
      if (min === null) min = [...active.keys()].sort()[0] ?? null;
      if (min === null) continue;
      const part = { vertical: dir === "V", at: Number(at), lo, hi };
      const list = owned.get(min);
      if (list) list.push(part);
      else owned.set(min, [part]);
    }
  }

  const same = (p: Point, q: Point) =>
    Math.abs(p.x - q.x) < 0.01 && Math.abs(p.y - q.y) < 0.01;
  /** Straight runs joined into polylines where exactly two of them meet. */
  const join = (runs: Point[][]): Point[][] => {
    const rest = runs.slice();
    const out: Point[][] = [];
    while (rest.length > 0) {
      const line = rest.pop()!;
      for (let grew = true; grew;) {
        grew = false;
        for (const tail of [true, false]) {
          const end = tail ? line[line.length - 1] : line[0];
          const hits = rest
            .map((r, i) => ({ r, i }))
            .filter(({ r }) => r.some((q) => same(q, end)));
          if (hits.length !== 1) continue;
          const { r, i } = hits[0];
          rest.splice(i, 1);
          if (tail) {
            const next = same(r[0], end) ? r : [...r].reverse();
            line.push(...next.slice(1));
          } else {
            const prev = same(r[r.length - 1], end) ? r : [...r].reverse();
            line.unshift(...prev.slice(0, -1));
          }
          grew = true;
          break;
        }
      }
      out.push(line);
    }
    return out;
  };

  const out = new Map<string, Point[][]>();
  for (const [id, parts] of owned) {
    // Runs on the same line that touch are one run.
    const byLine = new Map<string, Part[]>();
    for (const p of parts) {
      const key = `${p.vertical ? "V" : "H"}|${p.at}`;
      const list = byLine.get(key);
      if (list) list.push(p);
      else byLine.set(key, [p]);
    }
    const runs: Point[][] = [];
    for (const list of byLine.values()) {
      list.sort((p, q) => p.lo - q.lo);
      let cur = { ...list[0] };
      const flush = () => {
        runs.push(
          cur.vertical
            ? [{ x: cur.at, y: cur.lo }, { x: cur.at, y: cur.hi }]
            : [{ x: cur.lo, y: cur.at }, { x: cur.hi, y: cur.at }],
        );
      };
      for (const p of list.slice(1)) {
        if (p.lo <= cur.hi + 0.01) cur.hi = Math.max(cur.hi, p.hi);
        else {
          flush();
          cur = { ...p };
        }
      }
      flush();
    }
    out.set(id, join(runs));
  }
  return out;
}

/** A wire for [`junctionDots`]: its id, the ports it joins (wires that share ports are one net), its corners. */
export type DotWire = { id: string; a: string; b: string; points: Point[] };

/**
 * Where wires of one net really meet: a dot goes at every corner point with three or more wire
 * ends or runs coming together (a corner is two, a run passing through is two). Points at the
 * ends of wires are ports and get no dot. Returns the dots by the wire that draws them (the one
 * with the smallest id that touches the point).
 */
export function junctionDots(wires: DotWire[]): Map<string, Point[]> {
  // Wires that share a port are one net.
  const parent = new Map<string, string>();
  const find = (k: string): string => {
    let r = k;
    while ((parent.get(r) ?? r) !== r) r = parent.get(r) ?? r;
    parent.set(k, r);
    return r;
  };
  for (const w of wires) {
    parent.set(find(w.a), find(w.b));
  }
  const groups = new Map<string, DotWire[]>();
  for (const w of wires) {
    const g = find(w.a);
    const list = groups.get(g);
    if (list) list.push(w);
    else groups.set(g, [w]);
  }

  const key = (p: Point) => `${Math.round(p.x * 2)},${Math.round(p.y * 2)}`;
  const out = new Map<string, Point[]>();
  for (const group of groups.values()) {
    if (group.length < 2) continue;
    const ends = new Set<string>();
    // A point where wires meet: the distinct directions leaving it and who draws its dot.
    // Directions, not a count: two wires sharing one corner are still one corner.
    type Meet = { p: Point; rays: Set<string>; owner: string };
    const meets = new Map<string, Meet>();
    const meet = (p: Point, owner: string): Meet => {
      const k = key(p);
      const known = meets.get(k);
      if (known) {
        if (owner < known.owner) known.owner = owner;
        return known;
      }
      const made = { p, rays: new Set<string>(), owner };
      meets.set(k, made);
      return made;
    };
    const ray = (dx: number, dy: number) =>
      dx > 0 ? "R" : dx < 0 ? "L" : dy > 0 ? "D" : "U";
    for (const w of group) {
      const pts = w.points;
      ends.add(key(pts[0]));
      ends.add(key(pts[pts.length - 1]));
      for (let i = 0; i + 1 < pts.length; i++) {
        const a = pts[i];
        const b = pts[i + 1];
        if (Math.abs(a.x - b.x) < 0.01 && Math.abs(a.y - b.y) < 0.01) {
          continue;
        }
        meet(a, w.id).rays.add(ray(b.x - a.x, b.y - a.y));
        meet(b, w.id).rays.add(ray(a.x - b.x, a.y - b.y));
      }
    }
    // A run that passes through a corner of another wire adds both of its directions there.
    for (const w of group) {
      for (let i = 0; i + 1 < w.points.length; i++) {
        const a = w.points[i];
        const b = w.points[i + 1];
        if (Math.abs(a.x - b.x) < 0.01 && Math.abs(a.y - b.y) < 0.01) {
          continue;
        }
        const vertical = Math.abs(a.x - b.x) < 0.01;
        for (const m of meets.values()) {
          const onEnd = key(m.p) === key(a) || key(m.p) === key(b);
          if (onEnd) continue;
          const inside = vertical
            ? Math.abs(m.p.x - a.x) < 0.01 &&
              m.p.y > Math.min(a.y, b.y) + 0.25 &&
              m.p.y < Math.max(a.y, b.y) - 0.25
            : Math.abs(m.p.y - a.y) < 0.01 &&
              m.p.x > Math.min(a.x, b.x) + 0.25 &&
              m.p.x < Math.max(a.x, b.x) - 0.25;
          if (!inside) continue;
          if (vertical) {
            m.rays.add("U");
            m.rays.add("D");
          } else {
            m.rays.add("L");
            m.rays.add("R");
          }
          if (w.id < m.owner) m.owner = w.id;
        }
      }
    }
    for (const [k, m] of meets) {
      if (m.rays.size < 3 || ends.has(k)) continue;
      const list = out.get(m.owner);
      if (list) list.push(m.p);
      else out.set(m.owner, [m.p]);
    }
  }
  return out;
}
