import { buildPaste, copyBlocks, deleteOp, PASTE_STEP } from "../clipboard";
import { commonGroup } from "../groups";
import * as ipc from "../ipc";
import type { Shared } from "./shared";
import type { Get, SelectionSlice, Set } from "./types";

const same = (a: string[], b: string[]) =>
  a.length === b.length && a.every((x, i) => x === b[i]);

export function selectionSlice(
  set: Set,
  get: Get,
  { guard }: Shared,
): SelectionSlice {
  return {
    selected: null,
    select: (selected) =>
      set((s) => (s.selected === selected ? s : { selected })),
    selection: { nodes: [], edges: [] },
    setSelection: (nodes, edges) =>
      set((s) => {
        const single = nodes.length === 1 ? nodes[0] : null;
        if (
          same(s.selection.nodes, nodes) && same(s.selection.edges, edges) &&
          s.selected === single
        ) {
          return s;
        }
        return { selection: { nodes, edges }, selected: single };
      }),
    pendingSelect: null,
    focusBlock: (id) => {
      set({ pendingSelect: [id] });
      // The canvas applies the selection when it re-renders; focus after that.
      get().select(id);
      get().canvas?.select([id]);
      get().canvas?.focus(id);
    },
    clipboard: null,
    pasteCount: 0,
    copySelection: () => {
      const doc = get().doc;
      if (!doc) return;
      const clip = copyBlocks(doc.project, get().selection.nodes);
      if (clip) set({ clipboard: clip, pasteCount: 1 });
    },
    cutSelection: async () => {
      get().copySelection();
      // After a cut the originals are gone, so the first paste goes back to the same place.
      if (get().clipboard) set({ pasteCount: 0 });
      await get().deleteSelection();
    },
    paste: async () => {
      const { doc, clipboard, pasteCount } = get();
      if (!doc || !clipboard) return;
      const step = PASTE_STEP * pasteCount;
      const { op, ids } = buildPaste(doc.project, clipboard, {
        x: step,
        y: step,
      });
      set({ pasteCount: pasteCount + 1 });
      await get().applyAndSelect(op, ids);
    },
    duplicateSelection: async () => {
      const doc = get().doc;
      if (!doc) return;
      const clip = copyBlocks(doc.project, get().selection.nodes);
      if (!clip) return;
      const { op, ids } = buildPaste(doc.project, clip, {
        x: PASTE_STEP,
        y: PASTE_STEP,
      });
      await get().applyAndSelect(op, ids);
    },
    deleteSelection: async () => {
      const doc = get().doc;
      if (!doc) return;
      const { nodes, edges } = get().selection;
      const op = deleteOp(doc.project, nodes, edges);
      if (!op) return;
      set({ selection: { nodes: [], edges: [] }, selected: null });
      await get().apply(op);
    },
    groupSelection: async () => {
      const { doc, selection } = get();
      if (!doc) return;
      const free = selection.nodes.filter((id) =>
        !doc.project.blocks.find((b) => b.id === id)?.group
      );
      if (free.length === 0) return;
      const planned = await guard(() => ipc.planGroup(free, ""));
      if (planned) await get().apply(planned[0]);
    },
    cloneGroup: async (id) => {
      const { doc, selection } = get();
      if (!doc) return;
      const group = id ?? commonGroup(doc.project, selection.nodes);
      if (!group) return;
      const clone = await guard(() => ipc.planCloneGroup(group));
      if (!clone) return;
      await get().applyAndSelect(clone.op, clone.blocks.map((b) => b.id));
    },
    ungroup: async (id) => {
      const { doc, selection } = get();
      if (!doc) return;
      const group = id ?? commonGroup(doc.project, selection.nodes);
      if (!group) return;
      const op = await guard(() => ipc.planUngroup(group));
      if (op) await get().apply(op);
    },
    renameGroup: async (id, name) => {
      const op = await guard(() => ipc.planRenameGroup(id, name));
      if (op && op.Batch?.ops.length !== 0) {
        await get().apply(op);
      }
    },
  };
}
