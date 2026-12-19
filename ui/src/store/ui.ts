import * as ipc from "../ipc";
import type { Shared } from "./shared";
import type { Set, UiSlice } from "./types";

export function uiSlice(set: Set, { guard }: Shared): UiSlice {
  return {
    panelRequest: null,
    showPanel: (panel) =>
      set((s) => ({ panelRequest: { panel, seq: (s.panelRequest?.seq ?? 0) + 1 } })),
    quickAddOpen: false,
    setQuickAdd: (quickAddOpen) => set({ quickAddOpen }),
    exportOpen: false,
    setExportOpen: (exportOpen) => set({ exportOpen }),
    exporting: false,
    setExporting: (exporting) => set({ exporting }),
    library: [],
    loadLibrary: async () => {
      await guard(async () => set({ library: await ipc.listLibrary() }));
    },
    engines: [],
    loadEngines: async () => set({ engines: await ipc.listEngines() }),
    engineComparison: null,
    comparingEngines: false,
    compareEngines: async () => {
      set({ comparingEngines: true });
      try {
        set({ engineComparison: await ipc.compareEngines() });
      } catch {
        set({ engineComparison: null });
      } finally {
        set({ comparingEngines: false });
      }
    },
  };
}
