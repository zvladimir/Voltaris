// Helpers every slice uses: running a command of the core, taking its answer into the state,
// and showing what went wrong.

import { applyUpdate } from "../docUpdate";
import * as ipc from "../ipc";
import type { DocUpdate } from "../ipc";
import { traced } from "../perf";
import type { Get, Set } from "./types";

export type Shared = {
  /**
   * Runs a command that answers with a document update; on failure shows the error and re-reads
   * the state so the view resets. `name` labels the call in the opt-in measurements (perf.ts).
   */
  run: (call: () => Promise<DocUpdate>, name?: string) => Promise<void>;
  /**
   * Takes a document update into the state (clearing the last error unless told not to). A patch
   * that does not follow the state means updates went missing: the whole state is fetched
   * again. One that came late is dropped.
   */
  accept: (update: DocUpdate, clearError?: boolean) => Promise<void>;
  /** Runs `call`; a failure shows its message as the error. Never throws. */
  guard: <T>(call: () => Promise<T>) => Promise<T | undefined>;
};

export const message = (e: unknown) =>
  e instanceof Error ? e.message : String(e);

export function createShared(set: Set, get: Get): Shared {
  let componentSig = "";

  async function accept(update: DocUpdate, clearError = true): Promise<void> {
    const next = applyUpdate(get().doc, update);
    if (next === "stale") return;
    if (next === "resync") {
      const full = await ipc.getState();
      if (full.Full) {
        set(clearError ? { doc: full.Full, error: null } : { doc: full.Full });
      }
      return;
    }
    set(clearError ? { doc: next, error: null } : { doc: next });
  }

  async function run(call: () => Promise<DocUpdate>, name = "other") {
    try {
      await traced(name, call, (update) => void accept(update));
      const doc = get().doc;
      if (!doc) return;
      // The palette lists the project's own components; reload when they change.
      const sig = doc.project.components.map((c) => `${c.id}@${c.version}`)
        .join(",");
      if (sig !== componentSig) {
        componentSig = sig;
        void get().loadLibrary();
      }
    } catch (e) {
      set({ error: message(e) });
      try {
        await accept(await ipc.getState(), false);
      } catch {
        // keep the previous state; the error above is already shown
      }
    }
  }

  async function guard<T>(call: () => Promise<T>): Promise<T | undefined> {
    try {
      return await call();
    } catch (e) {
      set({ error: message(e) });
      return undefined;
    }
  }

  return { run, accept, guard };
}
