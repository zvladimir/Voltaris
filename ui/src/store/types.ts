// The shape of the store, slice by slice. Each slice lives in its own file and may read and
// write the others through `get` / `set`: it is one store.

import type { Area } from "../exportArea";
import type { StoreApi } from "zustand";
import type { Clip } from "../clipboard";
import type {
  DocState,
  EngineComparison,
  EngineInfo,
  EngineKind,
  FaultReport,
  LibraryEntry,
  Op,
  Pos,
  RunResult,
  ScenarioRow,
  Sweep,
  Timeline,
  TranConfig,
  TransientOutput,
} from "../ipc";

/** The analysis panels: tabs next to the schematic (see `dock/`). */
export type PanelId =
  | "sweeps"
  | "scenarios"
  | "netlist"
  | "problems"
  | "profiles"
  | "timeline"
  | "transient";

/** The document from the core, and the edits, files and widgets that change it. */
export type DocSlice = {
  doc: DocState | null;
  error: string | null;
  /** Asks what to do with unsaved changes; true when it is fine to go on (or to close). */
  confirmDiscard: () => Promise<boolean>;
  init: () => Promise<void>;
  /** Reads the whole state again (after the MCP agent changed the project). */
  reload: () => Promise<void>;
  apply: (op: Op) => Promise<void>;
  /** Applies the edit and selects `select` (ids, or `"new"` for every node that is new). */
  applyAndSelect: (op: Op, select: string[] | "new") => Promise<void>;
  undo: () => Promise<void>;
  redo: () => Promise<void>;
  newProject: () => Promise<void>;
  openProject: () => Promise<void>;
  saveProject: (saveAs?: boolean) => Promise<void>;
  setActiveScenario: (id: string | null) => Promise<void>;
  /** Selects the calculation engine: remembered on this machine and sent to the core. */
  setEngine: (kind: EngineKind) => Promise<void>;
  /** Adds a component at `pos`, wired to `connectFrom` when given. */
  addComponent: (
    id: string,
    version: number,
    pos: Pos,
    connectFrom?: string | null,
  ) => Promise<void>;
  /**
   * Adds a component the way an engineer expects: next to the selected block and wired to it,
   * or in the middle of the view, never on top of another block. The new block is selected.
   */
  addSmart: (id: string, version: number) => Promise<void>;
  saveComponent: (
    block: string,
    name: string,
    category: string,
  ) => Promise<void>;
  /** Services of the canvas, registered by it. */
  canvas: {
    center: () => Pos;
    focus: (id: string) => void;
    selectAll: () => void;
    /** Marks exactly these nodes as selected on the schematic. */
    select: (ids: string[]) => void;
    /** Selects one wire; with `add` the rest of the selection stays. */
    selectWire: (id: string, add: boolean) => void;
    /** Draws an area as a PNG or SVG; the result is the base64 of the file. */
    renderImage: (o: { area: Area; format: "png" | "svg"; scale: number }) => Promise<string>;
    /** False for a big scheme (it is drawn through a window and cannot be photographed whole). */
    canExport: () => boolean;
  } | null;
  /** Puts a new chart widget in the middle of the view and selects it. */
  addChart: () => Promise<void>;
  /** Puts a text field in the middle of the view; it starts with a hint to edit it. */
  addText: () => Promise<void>;
  addPage: () => Promise<void>;
  /** Same for a table of results; it lists the blocks from left to right. */
  addTable: () => Promise<void>;
};

/** What is selected on the canvas, the clipboard, and the edits made on a selection. */
export type SelectionSlice = {
  /** Block shown in the inspector. */
  selected: string | null;
  select: (id: string | null) => void;
  /** Everything selected on the canvas: blocks and wires. */
  selection: { nodes: string[]; edges: string[] };
  setSelection: (nodes: string[], edges: string[]) => void;
  /** Blocks to select once the next state arrives (after a paste). */
  pendingSelect: string[] | "new" | null;
  /** Selects and shows a block (used by the problem list). */
  focusBlock: (id: string) => void;
  clipboard: Clip | null;
  /** Pastes since the last copy; each paste moves a bit further from the original. */
  pasteCount: number;
  copySelection: () => void;
  cutSelection: () => Promise<void>;
  paste: () => Promise<void>;
  duplicateSelection: () => Promise<void>;
  deleteSelection: () => Promise<void>;
  /** Puts the selected blocks that are not in a group into a new one. */
  groupSelection: () => Promise<void>;
  /** Clones the group of the selection (or `id`) below its family. */
  cloneGroup: (id?: string) => Promise<void>;
  /** Takes the group of the selection (or `id`) apart. */
  ungroup: (id?: string) => Promise<void>;
  /** Renames a group; nothing happens when the name stays. */
  renameGroup: (id: string, name: string) => Promise<void>;
};

/** Sweeps, timelines and the scenario comparison. */
export type RunsSlice = {
  /** Sweep shown in the results table, with its cases. */
  selectedRun: string | null;
  runDetail: RunResult | null;
  selectRun: (id: string | null) => Promise<void>;
  startSweep: (sweep: Sweep) => Promise<void>;
  cancelRun: (id: string) => Promise<void>;
  deleteRun: (id: string) => Promise<void>;
  /** Timeline run shown in the timeline panel, with its curves. */
  selectedTimeline: string | null;
  timelineData: Timeline | null;
  selectTimeline: (id: string | null) => Promise<void>;
  startTimeline: (horizon: number | null) => Promise<void>;
  /** Re-reads the state and the selected run (after a `runs-changed` event). */
  refreshRuns: () => Promise<void>;
  /** Rows of the last scenario comparison. */
  comparison: ScenarioRow[] | null;
  comparing: boolean;
  compareScenarios: () => Promise<void>;
};

/** The quick calculation and the transient simulation. */
export type CalcSlice = {
  /** Recalculate automatically after every edit. */
  auto: boolean;
  setAuto: (auto: boolean) => void;
  calculating: boolean;
  calculate: () => Promise<void>;
  /** Cut sets and faults of the last calculation; `null` until one has run. */
  reliability: FaultReport | null;
  /** Model hash the report belongs to: another hash means it is out of date. */
  reliabilityHash: string | null;
  /** Last transient simulation. */
  transient: TransientOutput | null;
  transientRunning: boolean;
  runTransient: (config: TranConfig) => Promise<void>;
  cancelTransient: () => Promise<void>;
};

/** Requests to show a panel, the quick-add box and the component palette. */
export type UiSlice = {
  /** The last request to show a panel; the dock selects (or opens) its tab. `seq` makes every request new. */
  panelRequest: { panel: PanelId; seq: number } | null;
  showPanel: (panel: PanelId) => void;
  quickAddOpen: boolean;
  setQuickAdd: (open: boolean) => void;
  /** The export dialog is open. */
  exportOpen: boolean;
  setExportOpen: (open: boolean) => void;
  /** An export is being drawn: every block is drawn in full, in view or not. */
  exporting: boolean;
  setExporting: (on: boolean) => void;
  /** Built-in and project components for the palette. */
  library: LibraryEntry[];
  loadLibrary: () => Promise<void>;
  /** The engines and whether each can calculate now (settings dialog). */
  engines: EngineInfo[];
  loadEngines: () => Promise<void>;
  /** The last comparison of the two engines; `comparingEngines` while one runs. */
  engineComparison: EngineComparison | null;
  comparingEngines: boolean;
  compareEngines: () => Promise<void>;
};

export type Store = DocSlice & SelectionSlice & RunsSlice & CalcSlice & UiSlice;

export type Set = StoreApi<Store>["setState"];
export type Get = StoreApi<Store>["getState"];
