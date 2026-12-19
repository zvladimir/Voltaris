// The schematic as a picture: PNG or SVG of everything, or of one page, drawn from the live DOM
// of the canvas. The "exporting" handshake with the blocks lives here: while the picture is
// drawn every block is shown in full (not only those in view) and without selection marks.

import { toPng, toSvg } from "html-to-image";
import { type Area, exportBounds, fitScale } from "../exportArea";
import { inlineSvgStyles } from "./svgInline";

export type SnapshotRequest = { area: Area; format: "png" | "svg"; scale: number };

/** What the picture is drawn from. */
export type SnapshotSource = {
  /** The element around the canvas; it gets the class `exporting` while the picture is drawn. */
  canvasArea: HTMLElement | null;
  /** The nodes of the canvas with their sizes (React Flow's own nodes). */
  nodes: {
    id: string;
    type?: string;
    position: { x: number; y: number };
    measured?: { width?: number; height?: number };
    width?: number;
    height?: number;
  }[];
  /** Tells the blocks to draw in full (the store flag they read). */
  setExporting: (on: boolean) => void;
};

/** Waits for what was changed by `setExporting` to be drawn. */
const SETTLE_MS = 150;

/** Draws the picture and returns the file as base64. */
export async function renderSchematic(
  { area: wanted, format, scale }: SnapshotRequest,
  source: SnapshotSource,
): Promise<string> {
  const rects = source.nodes.map((n) => ({
    id: n.id,
    type: n.type,
    x: n.position.x,
    y: n.position.y,
    w: n.measured?.width ?? n.width ?? 160,
    h: n.measured?.height ?? n.height ?? 80,
  }));
  const b = exportBounds(rects, wanted);
  if (!b) throw new Error("nothing to export");
  const k = fitScale(b, scale);
  const [w, h] = [Math.round(b.w * k), Math.round(b.h * k)];
  const viewport = document.querySelector<HTMLElement>(".react-flow__viewport");
  const flow = document.querySelector<HTMLElement>(".react-flow");
  if (!viewport || !flow) throw new Error("the schematic is not on screen");
  // Every block is drawn in full, in view or not, with no selection marks, for the shot.
  source.setExporting(true);
  source.canvasArea?.classList.add("exporting");
  let restore = () => {};
  try {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await new Promise((r) => setTimeout(r, SETTLE_MS));
    restore = inlineSvgStyles(viewport);
    const options = {
      backgroundColor: getComputedStyle(flow).getPropertyValue("--canvas").trim() || "#ffffff",
      width: w,
      height: h,
      pixelRatio: 1,
      cacheBust: false,
      style: {
        width: `${w}px`,
        height: `${h}px`,
        transform: `translate(${-b.x * k}px, ${-b.y * k}px) scale(${k})`,
      },
      filter: (el: Node) =>
        !(el instanceof HTMLElement && el.classList.contains("react-flow__node-page")),
    };
    if (format === "png") {
      const url = await toPng(viewport, options);
      return url.slice(url.indexOf(",") + 1);
    }
    const url = await toSvg(viewport, options);
    const text = decodeURIComponent(url.slice(url.indexOf(",") + 1));
    const bytes = new TextEncoder().encode(text);
    let binary = "";
    for (let i = 0; i < bytes.length; i += 0x8000) {
      binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    }
    return btoa(binary);
  } finally {
    restore();
    source.canvasArea?.classList.remove("exporting");
    source.setExporting(false);
  }
}
