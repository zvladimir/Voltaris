// Defaults of the widgets that are added to the schematic (charts and tables have their own
// modules: charts.ts, tables.ts). Pure, so that the numbers are tested and live in one place.

import type { PageWidget, Pos, TextWidget } from "../ipc";

/** A page frame is about A-series in shape. */
export const PAGE_WIDTH = 420;
export const PAGE_HEIGHT = 594;
const PAGE_GRID = 20;

export function newText(id: string, sample: string): TextWidget {
  return { id, text: sample, font_size: 14, width: 260, height: 90 };
}

export function newPage(id: string, title: string): PageWidget {
  return { id, title, width: PAGE_WIDTH, height: PAGE_HEIGHT };
}

/** Top-left corner of a new page centred on `center`, on the grid. */
export function pageOrigin(center: { x: number | null; y: number | null }): Pos {
  return {
    x: Math.round(((center.x ?? 0) - PAGE_WIDTH / 2) / PAGE_GRID) * PAGE_GRID,
    y: Math.round(((center.y ?? 0) - PAGE_HEIGHT / 2) / PAGE_GRID) * PAGE_GRID,
  };
}
