// Widths of the side panels and the folded state of the left one, remembered between sessions
// (per machine, not in the project). The arrangement of the tabs of the work area is in
// dock/layout.ts.
import { readJson, writeJson } from "./localStore";
import { create } from "zustand";

const KEY = "voltaris.layout.v1";

type SidePanels = {
  libraryWidth: number;
  leftCollapsed: boolean;
  /** The properties panel folded to a thin rail. */
  rightCollapsed: boolean;
  inspectorWidth: number;
};

export const LIMITS = {
  library: [180, 420],
  inspector: [240, 560],
} as const;

/** Small windows start with the library out of the way: the schematic needs the room more. */
function defaults(): SidePanels {
  const narrow = typeof window !== "undefined" && window.innerWidth < 1280;
  return {
    libraryWidth: 272,
    leftCollapsed: narrow,
    rightCollapsed: false,
    inspectorWidth: 336,
  };
}

export const clamp = (v: number, [lo, hi]: readonly [number, number]) =>
  Math.min(hi, Math.max(lo, v));

function load(): SidePanels {
  const base = defaults();
  {
    const saved = readJson(KEY) as
      | Partial<SidePanels & { libraryCollapsed: boolean }>
      | null;
    if (saved && typeof saved === "object") {
      return {
        libraryWidth: clamp(
          Number(saved.libraryWidth ?? base.libraryWidth),
          LIMITS.library,
        ),
        leftCollapsed:
          saved.leftCollapsed ?? saved.libraryCollapsed ?? base.leftCollapsed,
        rightCollapsed: saved.rightCollapsed === true,
        inspectorWidth: clamp(
          Number(saved.inspectorWidth ?? base.inspectorWidth),
          LIMITS.inspector,
        ),
      };
    }
  }
  return base;
}

export const useSidePanels = create<
  SidePanels & { set: (patch: Partial<SidePanels>) => void }
>((set, get) => ({
  ...load(),
  set: (patch) => {
    set(patch);
    const { set: _unused, ...state } = get();
    writeJson(KEY, state);
  },
}));
