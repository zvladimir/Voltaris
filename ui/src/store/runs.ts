import * as ipc from "../ipc";
import { keepSelection } from "./keepSelection";
import type { Shared } from "./shared";
import type { Get, RunsSlice, Set } from "./types";

export function runsSlice(
  set: Set,
  get: Get,
  { run, accept, guard }: Shared,
): RunsSlice {
  return {
    selectedRun: null,
    runDetail: null,
    selectRun: async (id) => {
      set({ selectedRun: id, runDetail: null });
      if (id === null) return;
      await guard(async () => set({ runDetail: await ipc.getRun(id) }));
    },
    startSweep: async (sweep) => {
      let id: string | null = null;
      await run(async () => {
        const [started, update] = await ipc.startSweep(sweep);
        id = started;
        return update;
      });
      if (id !== null) await get().selectRun(id);
    },
    cancelRun: (id) => run(() => ipc.cancelRun(id)),
    deleteRun: async (id) => {
      if (get().selectedRun === id) set({ selectedRun: null, runDetail: null });
      if (get().selectedTimeline === id) {
        set({ selectedTimeline: null, timelineData: null });
      }
      await run(() => ipc.deleteRun(id));
    },
    selectedTimeline: null,
    timelineData: null,
    selectTimeline: async (id) => {
      set({ selectedTimeline: id, timelineData: null });
      if (id === null) return;
      await guard(async () => set({ timelineData: await ipc.getTimeline(id) }));
    },
    startTimeline: async (horizon) => {
      let id: string | null = null;
      await run(async () => {
        const [started, update] = await ipc.startTimeline(horizon);
        id = started;
        return update;
      });
      if (id !== null) await get().selectTimeline(id);
    },
    refreshRuns: () =>
      guard(async () => {
        await accept(await ipc.getChanges(), false);
        const doc = get().doc;
        if (!doc) return;
        const kept = keepSelection(
          doc.runs,
          get().selectedRun,
          get().selectedTimeline,
        );
        const detail = kept.run !== null ? await ipc.getRun(kept.run) : null;
        const timeline = kept.timeline !== null
          ? await ipc.getTimeline(kept.timeline)
          : null;
        set({
          runDetail: detail,
          timelineData: timeline,
          ...(detail === null ? { selectedRun: null } : {}),
          ...(timeline === null ? { selectedTimeline: null } : {}),
        });
      }),
    comparison: null,
    comparing: false,
    compareScenarios: async () => {
      if (get().comparing) return;
      set({ comparing: true });
      await guard(async () =>
        set({ comparison: await ipc.compareScenarios(), error: null })
      );
      set({ comparing: false });
    },
  };
}
