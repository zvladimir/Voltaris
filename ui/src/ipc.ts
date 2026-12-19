// Thin IPC layer: the only place that touches generated bindings.
// Keeping it separate from components keeps a future framework switch cheap.
import { commands as rawCommands, events } from "./bindings";
import type { McpView } from "./bindings";
import { timedCommands } from "./diag";
import { describeError } from "./errors";
import i18n from "./i18n";
import type {
  Block as BBlock,
  ChartWidget,
  Component as BComponent,
  DocPatch,
  DocState as BDocState,
  DocUpdate as BDocUpdate,
  Group as BGroup,
  LoadProfile,
  Origin,
  PageWidget,
  Project as BProject,
  Scenario as BScenario,
  ScenarioProfile,
  TableWidget,
  TextWidget,
  Variable,
} from "./bindings";

const commands = timedCommands(rawCommands);

export type {
  DraggedPort,
  Vocabulary,
  BlockKind,
  BlockResult,
  CaseResult,
  CaseState,
  ChartSeriesRef,
  ChartSource,
  ChartUnit,
  ChartWidget,
  CrossSection,
  CurrentMetric,
  CutSet,
  DiagCode,
  Diagnostic,
  DiodePoint,
  EfficiencyCurve,
  Energy,
  EngineComparison,
  EngineInfo,
  EngineKind,
  FaultCase,
  FaultMode,
  FaultReport,
  Finding,
  FindingCode,
  FindingSeverity,
  FormulaDiag,
  Geometry,
  Group,
  Interpolation,
  LoadProfile,
  Material,
  Op,
  OpResult,
  Peak,
  Pick,
  Pos,
  ProfileQuantity,
  ProfileShape,
  Quantity,
  Range,
  RunInfo,
  RunResult,
  ScenarioPick,
  ScenarioProfile,
  ScenarioRow,
  Series,
  Sweep,
  SweepAxis,
  TableColumn,
  PageWidget,
  TableWidget,
  TextWidget,
  Timeline,
  TranConfig,
  TranMetrics,
  TransientOutput,
  Variable,
  VoltageMetric,
} from "./bindings";

// The core always sends every field, but fields with a serde default are generated as optional.
// These types say what is really there.
type Block = Required<BBlock>;
export type Component = Required<BComponent>;
export type { Block };
export type Scenario = Omit<BScenario, "profiles"> & {
  profiles: ScenarioProfile[];
};
export type Project =
  & Omit<
    BProject,
    | "blocks"
    | "variables"
    | "scenarios"
    | "components"
    | "profiles"
    | "charts"
    | "tables"
    | "texts"
    | "pages"
    | "groups"
  >
  & {
    blocks: Block[];
    variables: Variable[];
    scenarios: Scenario[];
    components: Component[];
    profiles: LoadProfile[];
    charts: ChartWidget[];
    tables: TableWidget[];
    texts: TextWidget[];
    pages: PageWidget[];
    groups: BGroup[];
  };
export type DocState = Omit<BDocState, "project"> & { project: Project };
/** Answer of a command: the whole state, or what changed (see docUpdate.ts). */
export type DocUpdate =
  | { Full: DocState; Patch?: never }
  | { Patch: DocPatch; Full?: never };
export type LibraryEntry = { component: Component; origin: Origin };

type Result<T> = { status: "ok"; data: T } | {
  status: "error";
  error: unknown;
};

/** The data of a command, or an `Error` with the text of what the core reported. */
function unwrap(value: unknown): unknown {
  const r = value as Partial<Result<unknown>> | null;
  if (r?.status === "error") {
    throw new Error(
      describeError(r.error, (key, params) => i18n.t(key, params)),
    );
  }
  if (r?.status === "ok") return r.data;
  return value;
}

/** What a command gives back to the interface: the commands that send a document send a `DocUpdate`. */
type Typed<T> = T extends BDocUpdate ? DocUpdate
  : T extends [infer I, BDocUpdate] ? [I, DocUpdate]
  : T extends [BDocUpdate, infer R] ? [DocUpdate, R]
  : T;

/** The commands without the `Result` wrapper: the data, or a thrown `Error`. */
type Unwrapped<C> = {
  [K in keyof C]: C[K] extends (...args: infer A) => Promise<Result<infer T>>
    ? (...args: A) => Promise<Typed<T>>
    : C[K];
};

/** One place where the answer of every command is unwrapped (see `unwrap`). */
function unwrapCommands<C extends object>(commands: C): Unwrapped<C> {
  return new Proxy(commands, {
    get(target, key, receiver) {
      const value = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return async (...args: unknown[]) =>
        unwrap(await (value as (...a: unknown[]) => unknown).apply(target, args));
    },
  }) as Unwrapped<C>;
}

const api = unwrapCommands(commands);

export const {
  ping,
  getState,
  getChanges,
  applyOp,
  renameVariable,
  addBlock,
  /** The ops for groups come from the core; the caller applies them. */
  planGroup,
  planCloneGroup,
  planUngroup,
  planSplitWire,
  planRenameGroup,
  undo,
  redo,
  newProject,
  openProject,
  saveProject,
  runCalculation,
  analyzeFaults,
  startSweep,
  cancelRun,
  deleteRun,
  getRun,
  compareScenarios,
  setActiveScenario,
  setEngine,
  compareEngines,
  listEngines,
  addComponent,
  freePlace,
  vocabulary,
  saveComponent,
  /** Writes the text of an export to a file. */
  writeExport,
  /** Keeps a copy of the project, the log and a screenshot in `bugs/<stamp>/`; returns the folder. */
  captureBug,
  getNetlist,
  startTimeline,
  getTimeline,
  runTransient,
  cancelTransient,
  getMcpStatus,
  setMcpConfig,
  newMcpToken,
} = api;

// The generated types are looser than what the core really sends.
export const listLibrary = api.listLibrary as () => Promise<LibraryEntry[]>;
export const profileWaveform = api.profileWaveform as (
  profile: LoadProfile,
  horizon: number,
) => Promise<[number, number][]>;

/** Calls `listener` whenever a sweep batch changes. Returns the unsubscribe function. */
export async function onRunsChanged(listener: () => void): Promise<() => void> {
  return events.runsChanged.listen(() => listener());
}

// MCP server (an AI agent edits the project through it); the settings live in the core.
export type { AccessMode, McpConfig, McpProblem, McpStatus, McpView } from "./bindings";

/** Calls `listener` whenever the agent changed the project. */
export async function onMcpDocChanged(
  listener: () => void,
): Promise<() => void> {
  return events.mcpDocChanged.listen(() => listener());
}
/** Calls `listener` when the agent asks the canvas to measure its frame times. */
export async function onMcpBenchmark(
  listener: () => void,
): Promise<() => void> {
  return events.mcpBenchmark.listen(() => listener());
}
/** Calls `listener` when the agent asks the canvas to show a part of the scheme. */
export async function onMcpView(
  listener: (view: McpView) => void,
): Promise<() => void> {
  return events.mcpView.listen((e) => listener(e.payload));
}
/** Calls `listener` when a client connects or goes away. */
export async function onMcpConnection(
  listener: (connected: boolean) => void,
): Promise<() => void> {
  return events.mcpConnection.listen((e) => listener(e.payload.connected));
}
