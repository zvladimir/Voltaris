// The area of the schematic that an export takes, in canvas units.

export type Rect = { id: string; type?: string; x: number; y: number; w: number; h: number };
export type Area = { kind: "all" } | { kind: "page"; id: string };
export type Bounds = { x: number; y: number; w: number; h: number };

/** Space kept around the whole schematic (a page is taken exactly as it is). */
export const MARGIN = 24;

/** The page's own rectangle, or the box around everything that is not a page; `null` if empty. */
export function exportBounds(nodes: Rect[], area: Area): Bounds | null {
  if (area.kind === "page") {
    const p = nodes.find((n) => n.id === area.id && n.type === "page");
    return p ? { x: p.x, y: p.y, w: p.w, h: p.h } : null;
  }
  const items = nodes.filter((n) => n.type !== "page");
  if (items.length === 0) return null;
  const left = Math.min(...items.map((n) => n.x));
  const top = Math.min(...items.map((n) => n.y));
  const right = Math.max(...items.map((n) => n.x + n.w));
  const bottom = Math.max(...items.map((n) => n.y + n.h));
  return {
    x: left - MARGIN,
    y: top - MARGIN,
    w: right - left + 2 * MARGIN,
    h: bottom - top + 2 * MARGIN,
  };
}

/** Largest side of an exported picture, in pixels (browsers refuse bigger canvases). */
export const MAX_SIDE = 16000;

/** Most pixels in all (a canvas of that size still fits in memory). */
export const MAX_PIXELS = 120_000_000;

/** The largest of the wanted scales that keeps the picture inside `MAX_SIDE` and `MAX_PIXELS`. */
export function fitScale(b: Bounds, wanted: number): number {
  return Math.min(
    wanted,
    MAX_SIDE / Math.max(b.w, b.h),
    Math.sqrt(MAX_PIXELS / (b.w * b.h)),
  );
}
