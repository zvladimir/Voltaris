// The view of the schematic: which part of it is on screen, when it is fitted again, and (for a
// big scheme, see window.ts) which blocks React Flow is given. Everything about "where is the
// canvas looking" lives here; the rest of the editor asks through `ViewportControls`.

import { useReactFlow } from "@xyflow/react";
import {
  type RefObject,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Project } from "../ipc";
import { useStore } from "../store";
import {
  BIG_SCHEME,
  fitAll,
  pickWindow,
  type View,
  type Window,
  windowedProject,
} from "./window";

export type ViewState = { x: number; y: number; zoom: number };

/** What the rest of the editor may ask of the viewport. The object never changes. */
export type ViewportControls = {
  isBig: () => boolean;
  project: () => Project | undefined;
  size: () => { width: number; height: number };
  /** Puts the whole scheme in view. */
  fitScheme: (opts?: { padding: number; maxZoom?: number }) => void;
  /** Jumps to `v` (the window of a big scheme follows). */
  moveTo: (v: ViewState, opts?: { duration?: number }) => void;
  /** Follows a view React Flow is moving to by itself (a pan in progress). */
  follow: (v: ViewState) => void;
  /** Goes to a block. */
  focus: (id: string) => void;
  /** The user took the view over: panel changes no longer re-fit it under their hands. */
  takeOver: () => void;
  /** The user asked for the whole scheme again: panel changes may re-fit it. */
  release: () => void;
};

export type Viewport = {
  controls: ViewportControls;
  big: boolean;
  view: View;
  win: Window | null;
  /** The part of the project React Flow is given. */
  shown: Project | undefined;
  /** Reports the view React Flow moved to (cheap: only a big scheme needs it). */
  scheduleView: (v: ViewState) => void;
};

/** How long React Flow needs to measure blocks it was just given. */
const MEASURE_MS = 150;
/** React Flow fits a big scheme to its few blocks in view; the view is put right after this. */
const FIRST_FIT_MS = 300;
/** The room around the canvas stops changing; fit after this. */
const RESIZE_MS = 120;
/** Pick the window of a big scheme after the view stops moving for this long. */
const WINDOW_MS = 60;

export function useViewport(
  area: RefObject<HTMLDivElement | null>,
  project: Project | undefined,
): Viewport {
  const { fitView, setViewport } = useReactFlow();
  // A big scheme is shown through a window: React Flow gets only what is in view, and an overview
  // drawn on a canvas stands in while too many blocks are (see editor/window.ts).
  const big = (project?.blocks.length ?? 0) > BIG_SCHEME;
  const [size, setSize] = useState({ width: 1000, height: 700 });
  const [vp, setVp] = useState<ViewState>({ x: 0, y: 0, zoom: 1 });
  const view: View = useMemo(() => ({ ...vp, ...size }), [vp, size]);
  const [win, setWin] = useState<Window | null>(null);
  useEffect(() => {
    if (!big || !project) {
      setWin(null);
      return;
    }
    const timer = setTimeout(() => {
      const next = pickWindow(project, view);
      setWin((prev) =>
        prev && prev.overview === next.overview &&
          prev.inView === next.inView &&
          prev.ids.size === next.ids.size &&
          [...next.ids].every((id) => prev.ids.has(id))
          ? prev
          : next
      );
    }, WINDOW_MS);
    return () => clearTimeout(timer);
  }, [big, project, view]);
  // What React Flow is given. Until the window is known a big scheme gets nothing at all.
  const shown = useMemo(() => {
    if (!project || !big) return project;
    if (!win || win.overview) return { ...project, blocks: [], wires: [] };
    return windowedProject(project, win.ids);
  }, [project, big, win]);

  // The latest values, for callbacks that must not change.
  const bigRef = useRef(big);
  bigRef.current = big;
  const projectRef = useRef(project);
  projectRef.current = project;
  const sizeRef = useRef(size);
  sizeRef.current = size;
  /** Once the user pans or zooms, panel changes no longer re-fit the view under their hands. */
  const userMoved = useRef(false);

  const pendingView = useRef<ViewState | null>(null);
  const scheduleView = useCallback((v: ViewState) => {
    // Only a big scheme needs to know the view (to pick what is in it): for the others a pan
    // must not draw this component again.
    if (!bigRef.current) return;
    if (pendingView.current === null) {
      requestAnimationFrame(() => {
        if (pendingView.current) setVp(pendingView.current);
        pendingView.current = null;
      });
    }
    pendingView.current = v;
  }, []);

  // The whole of a big scheme in view: React Flow cannot do that for it (it is not given the
  // blocks that are out of view).
  const fitBig = useCallback(() => {
    const p = projectRef.current;
    if (!p) return;
    const v = fitAll(p, sizeRef.current.width, sizeRef.current.height);
    void setViewport(v, { duration: 0 });
    setVp(v);
  }, [setViewport]);

  const controls: ViewportControls = useMemo(() => ({
    isBig: () => bigRef.current,
    project: () => projectRef.current,
    size: () => sizeRef.current,
    fitScheme: (opts = { padding: 0.12, maxZoom: 1 }) => {
      if (bigRef.current) fitBig();
      else void fitView({ ...opts, duration: 0 });
    },
    moveTo: (v, opts) => {
      void setViewport(v, { duration: opts?.duration ?? 0 });
      if (bigRef.current) setVp(v);
    },
    follow: (v) => {
      void setViewport(v, { duration: 0 });
      scheduleView(v);
    },
    focus: (id) => {
      // A big scheme has only what is in view on the canvas: go to the block by its position.
      const at = bigRef.current ? projectRef.current?.layout[id] : undefined;
      if (at) {
        const { width, height } = sizeRef.current;
        const v = {
          x: width / 2 - ((at.x ?? 0) + 110),
          y: height / 2 - ((at.y ?? 0) + 65),
          zoom: 1,
        };
        userMoved.current = true;
        void setViewport(v, { duration: 200 });
        setVp(v);
        return;
      }
      void fitView({ nodes: [{ id }], maxZoom: 1.1, padding: 1.2, duration: 200 });
    },
    takeOver: () => {
      userMoved.current = true;
    },
    release: () => {
      userMoved.current = false;
    },
  }), [fitBig, fitView, scheduleView, setViewport]);

  // A scheme that was just opened (or a new one) is fitted, whatever the view was before and
  // however big it is (until the user takes the view over).
  const docPath = useStore((s) => s.doc?.path ?? null);
  const fittedKey = useRef("");
  useEffect(() => {
    if (!project) return;
    const key = `${docPath}|${project.name}`;
    if (key === fittedKey.current) return;
    fittedKey.current = key;
    userMoved.current = false;
    if (bigRef.current) {
      fitBig();
      // React Flow fits the view by itself when it gets its first blocks, and then to the few
      // that are in the window, not to the scheme: the view is put right again afterwards.
      setTimeout(() => {
        if (!userMoved.current && bigRef.current) fitBig();
      }, FIRST_FIT_MS);
      return;
    }
    // The blocks are measured a moment after they are given to the canvas.
    setTimeout(() => {
      void fitView({ padding: 0.12, maxZoom: 1, duration: 0 });
    }, MEASURE_MS);
  }, [project, docPath, fitBig, fitView]);

  // Keep the whole scheme in view while the panels around the canvas move (until the user
  // takes over the view themselves).
  useEffect(() => {
    const el = area.current;
    if (!el) return;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const observer = new ResizeObserver(() => {
      setSize({ width: el.clientWidth, height: el.clientHeight });
      if (userMoved.current) return;
      if (timer !== null) clearTimeout(timer);
      timer = setTimeout(() => controls.fitScheme(), RESIZE_MS);
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
      if (timer !== null) clearTimeout(timer);
    };
  }, [area, controls]);

  return { controls, big, view, win, shown, scheduleView };
}
