// Big schemes. React Flow keeps a DOM element, a measurement and a few subscriptions for every
// block and wire it is given, so a scheme of ten thousand blocks froze the window for tens of
// seconds (and fitting it all into view puts every block in view, so culling cannot help). Above
// `BIG_SCHEME` blocks the canvas is given only what is in view, and when too many blocks are in
// view for that, an overview drawn on a canvas stands in until the user zooms in.

import type { Project } from "../ipc";

/** A scheme with more blocks than this is shown through a window. */
export const BIG_SCHEME = 400;
/** Most blocks handed to React Flow at once. */
export const MAX_IN_VIEW = 300;
/** The size of a block on the canvas, for deciding what is in view (canvas units). */
const BLOCK_W = 220;
const BLOCK_H = 130;

/** What React Flow's viewport says, with the size of the canvas: flow x = (screen x - x) / zoom. */
export type View = {
  x: number;
  y: number;
  zoom: number;
  width: number;
  height: number;
};

/** The part of the canvas in view, in canvas units, widened by `margin` of its size. */
export function viewBox(v: View, margin = 0.25) {
  const w = v.width / v.zoom;
  const h = v.height / v.zoom;
  const left = -v.x / v.zoom - w * margin;
  const top = -v.y / v.zoom - h * margin;
  return {
    left,
    top,
    right: left + w * (1 + 2 * margin),
    bottom: top + h * (1 + 2 * margin),
  };
}

export type Window = {
  /** Ids of the blocks to draw; empty in the overview. */
  ids: Set<string>;
  /** How many blocks are in view. */
  inView: number;
  /** Too many in view: draw the overview, not the blocks. */
  overview: boolean;
};

/** The blocks in view, or the overview when there are more than `cap` of them. */
export function pickWindow(
  project: Project,
  view: View,
  cap = MAX_IN_VIEW,
): Window {
  const box = viewBox(view);
  const ids = new Set<string>();
  let inView = 0;
  for (const b of project.blocks) {
    const p = project.layout[b.id];
    if (!p) continue;
    const [x, y] = [p.x ?? 0, p.y ?? 0];
    if (
      x + BLOCK_W >= box.left && x <= box.right &&
      y + BLOCK_H >= box.top && y <= box.bottom
    ) {
      inView += 1;
      if (inView <= cap) ids.add(b.id);
    }
  }
  return inView > cap
    ? { ids: new Set(), inView, overview: true }
    : { ids, inView, overview: false };
}

/** The project with only the blocks of `ids` and the wires between them. */
export function windowedProject(project: Project, ids: Set<string>): Project {
  return {
    ...project,
    blocks: project.blocks.filter((b) => ids.has(b.id)),
    wires: project.wires.filter((w) =>
      ids.has(w.from.block) && ids.has(w.to.block)
    ),
  };
}

/** The viewport that fits every block into a canvas of `width` x `height`. */
export function fitAll(
  project: Project,
  width: number,
  height: number,
  { padding = 0.08, minZoom = 0.005, maxZoom = 1 } = {},
): { x: number; y: number; zoom: number } {
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (const b of project.blocks) {
    const p = project.layout[b.id];
    if (!p) continue;
    const [x, y] = [p.x ?? 0, p.y ?? 0];
    left = Math.min(left, x);
    top = Math.min(top, y);
    right = Math.max(right, x + BLOCK_W);
    bottom = Math.max(bottom, y + BLOCK_H);
  }
  if (!Number.isFinite(left)) return { x: 0, y: 0, zoom: 1 };
  const w = Math.max(right - left, 1);
  const h = Math.max(bottom - top, 1);
  const zoom = Math.min(
    maxZoom,
    Math.max(
      minZoom,
      Math.min(
        width / (w * (1 + 2 * padding)),
        height / (h * (1 + 2 * padding)),
      ),
    ),
  );
  return {
    x: (width - w * zoom) / 2 - left * zoom,
    y: (height - h * zoom) / 2 - top * zoom,
    zoom,
  };
}
