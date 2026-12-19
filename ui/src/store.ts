// The frontend state: one Zustand store made of slices (see store/). It holds a projection of
// the document the core owns, kept up to date with the updates the core sends.

import { create } from "zustand";
import { calcSlice } from "./store/calc";
import { docSlice } from "./store/doc";
import { runsSlice } from "./store/runs";
import { selectionSlice } from "./store/selection";
import { createShared } from "./store/shared";
import type { Store } from "./store/types";
import { uiSlice } from "./store/ui";

export type { PanelId, Store } from "./store/types";

export const useStore = create<Store>((set, get) => {
  const shared = createShared(set, get);
  return {
    ...docSlice(set, get, shared),
    ...selectionSlice(set, get, shared),
    ...runsSlice(set, get, shared),
    ...calcSlice(set, get, shared),
    ...uiSlice(set, shared),
  };
});
