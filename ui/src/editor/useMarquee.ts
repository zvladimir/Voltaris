import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { log } from "../diag";
import { isTyping } from "../shortcuts";
import {
  type Point,
  polylineHitsRect,
  type Rect,
  rectFrom,
  rectsIntersect,
} from "../marquee";
import type { Pick } from "./pick";

/** A drag shorter than this is a click, not a selection rectangle. */
const MARQUEE_MIN = 4;

type Options = {
  area: RefObject<HTMLDivElement | null>;
  /** The corners of a wire in flow coordinates, by wire id. */
  pointsOf: (wire: string) => Point[] | undefined;
  toScreen: (p: Point) => Point;
  /** What to do with the blocks and wires the rectangle touches. */
  pick: (p: Pick) => void;
};

/**
 * The selection rectangle dragged on empty canvas: the pointer handlers for the canvas area, the
 * rectangle to draw (client coordinates) and the scan of the blocks and wires it touches. Space
 * held down turns the left button into panning, and Escape drops the rectangle.
 */
export function useMarquee({ area, pointsOf, toScreen, pick }: Options) {
  const [marquee, setMarquee] = useState<Rect | null>(null);
  const drag = useRef<{ from: Point; add: boolean; active: boolean } | null>(null);
  const spaceDown = useRef(false);

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.code === "Space" && !isTyping(e.target)) spaceDown.current = true;
      if (e.key === "Escape" && drag.current) {
        drag.current = null;
        setMarquee(null);
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.code === "Space") spaceDown.current = false;
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
    };
  }, []);

  /** Selects every block and wire the rectangle touches; with `add` keeps the current selection. */
  const apply = useCallback((rect: Rect, add: boolean) => {
    const el = area.current;
    if (!el) return;
    const t0 = performance.now();
    const nodeHits = new Set<string>();
    el.querySelectorAll<HTMLElement>(".react-flow__node").forEach((n) => {
      const r = n.getBoundingClientRect();
      if (
        rectsIntersect(rect, { left: r.left, top: r.top, right: r.right, bottom: r.bottom }) &&
        n.dataset.id
      ) {
        nodeHits.add(n.dataset.id);
      }
    });
    const t1 = performance.now();
    const edgeHits = new Set<string>();
    el.querySelectorAll<SVGGElement>(".react-flow__edge").forEach((g) => {
      // Most wires are nowhere near the rectangle: their bounding box says so at once, and only
      // the rest are walked along (that walk is what used to take seconds).
      const box = g.getBoundingClientRect();
      if (
        !rectsIntersect(rect, {
          left: box.left,
          top: box.top,
          right: box.right,
          bottom: box.bottom,
        })
      ) return;
      const id = g.getAttribute("data-id");
      const corners = id ? pointsOf(id) : undefined;
      if (id && corners && polylineHitsRect(corners.map(toScreen), rect)) edgeHits.add(id);
    });
    const t2 = performance.now();
    log("marquee", {
      nodeScanMs: Math.round(t1 - t0),
      edgeScanMs: Math.round(t2 - t1),
      nodes: nodeHits.size,
      edges: edgeHits.size,
    });
    pick({ nodes: nodeHits, edges: edgeHits, add });
  }, [area, pointsOf, toScreen, pick]);

  const handlers = {
    onPointerDown: (e: React.PointerEvent<HTMLDivElement>) => {
      const target = e.target as HTMLElement;
      // Only empty canvas starts a rectangle; blocks, wires and controls keep their own behaviour.
      if (
        e.button !== 0 || spaceDown.current ||
        !target.classList.contains("react-flow__pane")
      ) return;
      drag.current = {
        from: { x: e.clientX, y: e.clientY },
        add: e.shiftKey || e.ctrlKey || e.metaKey,
        active: false,
      };
    },
    onPointerMove: (e: React.PointerEvent<HTMLDivElement>) => {
      const d = drag.current;
      if (!d) return;
      const here = { x: e.clientX, y: e.clientY };
      if (!d.active) {
        if (Math.hypot(here.x - d.from.x, here.y - d.from.y) < MARQUEE_MIN) return;
        d.active = true;
        // Keep receiving the pointer when it leaves the canvas; a plain click is not captured.
        e.currentTarget.setPointerCapture(e.pointerId);
      }
      setMarquee(rectFrom(d.from, here));
    },
    onPointerUp: (e: React.PointerEvent<HTMLDivElement>) => {
      const d = drag.current;
      drag.current = null;
      if (!d?.active) return;
      apply(rectFrom(d.from, { x: e.clientX, y: e.clientY }), d.add);
      setMarquee(null);
    },
    onPointerCancel: () => {
      drag.current = null;
      setMarquee(null);
    },
  };

  return { marquee, handlers };
}
