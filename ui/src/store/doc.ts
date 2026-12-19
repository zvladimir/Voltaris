import { message, open, save } from "@tauri-apps/plugin-dialog";
import { newChart } from "../charts";
import { newPage, newText, pageOrigin } from "../editor/widgets";
import i18n from "../i18n";
import * as ipc from "../ipc";
import { setVocabulary } from "../params";
import { useSettings } from "../settings";
import { newTable } from "../tables";
import { message as errorText, type Shared } from "./shared";
import type { DocSlice, Get, Set } from "./types";

const FILTERS = [{ name: "Voltaris", extensions: ["voltaris"] }];

/** What belongs to the project being replaced. */
const NOTHING_SELECTED = {
  selected: null,
  selectedRun: null,
  runDetail: null,
  selectedTimeline: null,
  timelineData: null,
  transient: null,
  comparison: null,
  engineComparison: null,
  reliability: null,
  reliabilityHash: null,
};

export function docSlice(set: Set, get: Get, { run }: Shared): DocSlice {
  /**
   * Asks what to do with unsaved changes before the project is replaced or the program closes.
   * True when it is fine to go on (saved, or the user chose not to keep them).
   */
  async function confirmDiscard(): Promise<boolean> {
    const doc = get().doc;
    if (!doc?.dirty) return true;
    const file = doc.path ? doc.path.split(/[\\/]/).pop() : i18n.t("file.untitled");
    const yes = i18n.t("file.saveShort");
    const no = i18n.t("file.dontSave");
    const answer = await message(i18n.t("file.unsavedText", { name: file }), {
      title: i18n.t("file.unsavedTitle"),
      kind: "warning",
      buttons: { yes, no, cancel: i18n.t("dialogs.cancel") },
    });
    if (answer === no) return true;
    if (answer !== yes) return false;
    await get().saveProject();
    // A "Save as" that was cancelled leaves the changes unsaved: stay.
    return !get().doc?.dirty;
  }

  /** Where a new widget goes: the middle of the view, not on top of anything. */
  const freeSpot = async () => {
    const { doc, canvas } = get();
    if (!doc) return null;
    const middle = canvas?.center() ?? { x: 0, y: 0 };
    return (await placeAt(null, middle)) ?? null;
  };
  /** The core's placement rule (see `Core::free_place`); `from` is the block it goes next to. */
  const placeAt = async (from: string | null, near: { x: number | null; y: number | null } | null) => {
    try {
      return await ipc.freePlace(from, from ? null : near?.x ?? 0, from ? null : near?.y ?? 0);
    } catch (e) {
      set({ error: errorText(e) });
      return undefined;
    }
  };

  return {
    doc: null,
    error: null,
    confirmDiscard,
    init: async () => {
      // The engine is a machine setting: the core learns it before anything is calculated.
      await ipc.setEngine(useSettings.getState().engine).catch(() => undefined);
      setVocabulary(await ipc.vocabulary());
      await run(ipc.getState);
      await get().loadLibrary();
    },
    reload: () => run(ipc.getState, "reload"),
    apply: (op) => run(() => ipc.applyOp(op), "apply_op"),
    // The canvas selects `select` when it shows the result of the edit (see `pendingSelect`).
    applyAndSelect: async (op, select) => {
      set({ pendingSelect: select });
      await get().apply(op);
    },
    undo: () => run(ipc.undo, "undo"),
    redo: () => run(ipc.redo, "redo"),
    newProject: async () => {
      if (!(await confirmDiscard())) return;
      set(NOTHING_SELECTED);
      await run(ipc.newProject);
    },
    openProject: async () => {
      if (!(await confirmDiscard())) return;
      const path = await open({ filters: FILTERS, title: i18n.t("file.openTitle") });
      if (typeof path !== "string") return;
      set(NOTHING_SELECTED);
      let dropped: string[] = [];
      await run(async () => {
        const [update, names] = await ipc.openProject(path);
        dropped = names;
        return update;
      });
      if (dropped.length > 0) {
        await message(i18n.t("file.droppedModels", { names: dropped.join("\n") }), {
          kind: "warning",
        });
      }
    },
    saveProject: async (saveAs = false) => {
      let path: string | null = saveAs ? null : (get().doc?.path ?? null);
      if (path === null) {
        path = await save({
          title: i18n.t("file.saveTitle"),
          filters: FILTERS,
          defaultPath: get().doc?.path?.split(/[\\/]/).pop() ?? "project.voltaris",
        });
        if (path === null) return;
      }
      const target = path;
      await run(() => ipc.saveProject(target));
    },
    setEngine: async (kind) => {
      useSettings.getState().setEngineChoice(kind);
      await run(() => ipc.setEngine(kind));
    },
    setActiveScenario: (id) => run(() => ipc.setActiveScenario(id)),
    // The new block becomes the selection.
    addComponent: (id, version, pos, connectFrom = null) => {
      set({ pendingSelect: "new" });
      return run(
        () => ipc.addComponent(id, version, pos, connectFrom),
        "add_component",
      );
    },
    addSmart: async (id, version) => {
      const { doc, selection, canvas } = get();
      if (!doc) return;
      const anchor = selection.nodes.length === 1 ? selection.nodes[0] : null;
      const anchorBlock = doc.project.blocks.find((b) => b.id === anchor);
      const canWire = anchorBlock?.ports.some((p) => p.direction === "Out") ??
        false;
      const pos = await placeAt(anchor, canvas?.center() ?? { x: 0, y: 0 });
      if (!pos) return;
      await get().addComponent(id, version, pos, canWire ? anchor : null);
    },
    saveComponent: async (block, name, category) => {
      await run(() => ipc.saveComponent(block, { en: name }, category));
      await get().loadLibrary();
    },
    canvas: null,
    addChart: async () => {
      const pos = await freeSpot();
      if (!pos) return;
      const id = crypto.randomUUID();
      await get().applyAndSelect({
        SetChart: {
          id,
          chart: newChart(id, i18n.t("chartw.defaultTitle")),
          pos,
        },
      }, [id]);
    },
    addText: async () => {
      const pos = await freeSpot();
      if (!pos) return;
      const id = crypto.randomUUID();
      await get().applyAndSelect({
        SetText: {
          id,
          text: newText(id, i18n.t("textw.sample")),
          pos,
        },
      }, [id]);
    },
    addPage: async () => {
      const { doc, canvas } = get();
      if (!doc) return;
      const id = crypto.randomUUID();
      const c = canvas?.center() ?? { x: 0, y: 0 };
      const n = doc.project.pages.length + 1;
      const pos = pageOrigin(c);
      await get().applyAndSelect({
        SetPage: {
          id,
          page: newPage(id, i18n.t("pagew.defaultTitle", { n })),
          pos,
        },
      }, [id]);
    },
    addTable: async () => {
      const doc = get().doc;
      const pos = await freeSpot();
      if (!doc || !pos) return;
      const id = crypto.randomUUID();
      const { project } = doc;
      // Left to right, then top to bottom: the way the scheme reads.
      const blocks = [...project.blocks]
        .sort((a, b) => {
          const pa = project.layout[a.id];
          const pb = project.layout[b.id];
          return (pa?.x ?? 0) - (pb?.x ?? 0) || (pa?.y ?? 0) - (pb?.y ?? 0);
        })
        .map((b) => b.id);
      await get().applyAndSelect({
        SetTable: {
          id,
          table: newTable(id, i18n.t("tablew.defaultTitle"), blocks),
          pos,
        },
      }, [id]);
    },
  };
}
