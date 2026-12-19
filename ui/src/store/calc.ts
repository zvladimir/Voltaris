import * as ipc from "../ipc";
import type { FaultReport } from "../ipc";
import { traced } from "../perf";
import { message, type Shared } from "./shared";
import type { CalcSlice, Get, Set } from "./types";

export function calcSlice(
  set: Set,
  get: Get,
  { accept, guard }: Shared,
): CalcSlice {
  return {
    auto: true,
    setAuto: (auto) => set({ auto }),
    calculating: false,
    reliability: null,
    reliabilityHash: null,
    calculate: async () => {
      if (get().calculating) return;
      set({ calculating: true });
      try {
        const update = await traced(
          "run_calculation",
          ipc.runCalculation,
          () => {},
        );
        await accept(update);
        const hash = get().doc?.model_hash ?? null;
        try {
          const report: FaultReport = await ipc.analyzeFaults(3);
          set({ reliability: report, reliabilityHash: hash });
        } catch {
          // The operating point is still good; the reliability part simply has no answer.
          set({ reliability: null, reliabilityHash: null });
        }
      } catch (e) {
        // Stop auto-recalculation, otherwise a failing call would be retried forever.
        set({ error: message(e), auto: false });
      } finally {
        set({ calculating: false });
      }
    },
    transient: null,
    transientRunning: false,
    runTransient: async (config) => {
      set({ transientRunning: true });
      await guard(async () =>
        set({ transient: await ipc.runTransient(config), error: null })
      );
      set({ transientRunning: false });
    },
    cancelTransient: async () => {
      await guard(() => ipc.cancelTransient());
    },
  };
}
