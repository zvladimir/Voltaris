// React Flow nodes and edges built from the project. The core owns the model; the canvas keeps
// React Flow's own state (selection, measured size, dragging) on the node objects. A node whose
// inputs did not change is handed back as the same object, and when nothing changed the same
// list is: React Flow then leaves the node, or the whole canvas, alone. Patches from the core keep
// unchanged blocks as the same objects (see docUpdate.ts), which is what makes this work.

import type { Edge } from "@xyflow/react";
import type {
  Finding,
  FormulaDiag,
  OpResult,
  Pos,
  Project,
  Timeline,
} from "../ipc";
import type {
  AnyNode,
  BlockNode,
  ChartNodeT,
  Severity,
  TableNodeT,
  PageNodeT,
  TextNodeT,
} from "./types";

export type NodeInputs = {
  project: Project;
  result: OpResult | null | undefined;
  /** Weak places found by the analysis (a limit exceeded, …). */
  findings?: Finding[] | null;
  /** Formulas that cannot be evaluated, per block. */
  formulaErrors?: FormulaDiag[];
  stale: boolean;
  /** Curves for charts that show the timeline and the transient simulation. */
  timeline: Timeline | null;
  transient: Timeline | null;
  /** Nodes to select: these ids, every node that is new (`"new"`), or keep the selection. */
  pending: string[] | "new" | null;
  /** The scenario whose switches apply, if any. */
  activeScenario: string | null;
};

/** Something that marks a block: a diagnostic, a finding or a formula problem. */
export type Problem = {
  block?: string | null;
  severity: "Error" | "Warning" | "Info";
};

/** The worst severity of each block over any number of problem lists. */
export function severities(
  ...lists: (readonly Problem[] | null | undefined)[]
): Map<string, Severity> {
  const out = new Map<string, Severity>();
  for (const item of lists.flatMap((list) => list ?? [])) {
    if (!item.block) continue;
    if (item.severity === "Error") out.set(item.block, "error");
    else if (item.severity === "Warning" && !out.has(item.block)) {
      out.set(item.block, "warning");
    }
  }
  return out;
}

const samePos = (a: Pos, b: Pos) => a.x === b.x && a.y === b.y;

export function syncNodes(prev: AnyNode[], inp: NodeInputs): AnyNode[] {
  const { project, result, stale, pending } = inp;
  const old = new Map(prev.map((n) => [n.id, n]));
  const pick = pending === null ? null : pending === "new"
    ? new Set(
      [...project.blocks, ...project.charts].map((x) => x.id).filter((id) =>
        !old.has(id)
      ),
    )
    : new Set(pending);
  const where = (id: string, before: AnyNode | undefined): Pos => {
    // Do not yank a node that is being dragged when a calculation result arrives.
    if (before?.dragging) return before.position;
    const pos = project.layout[id];
    return { x: pos?.x ?? 0, y: pos?.y ?? 0 };
  };
  const worst = severities(
    result?.diagnostics,
    inp.findings,
    inp.formulaErrors?.map((d) => ({
      block: d.block,
      severity: "Error" as const,
    })),
  );
  const shorted = new Set(
    (project.scenarios.find((s) => s.id === inp.activeScenario)?.switches ?? [])
      .filter((s) => s.short)
      .map((s) => s.block),
  );

  const blocks = project.blocks.map((block): AnyNode => {
    const before = old.get(block.id);
    const position = where(block.id, before);
    const data = {
      block,
      result: result?.blocks[block.id] ?? undefined,
      severity: worst.get(block.id),
      stale,
      shorted: shorted.has(block.id),
    };
    if (
      before?.type === "block" && !pick && samePos(before.position, position) &&
      before.data.block === data.block && before.data.result === data.result &&
      before.data.severity === data.severity && before.data.stale === stale &&
      before.data.shorted === data.shorted
    ) {
      return before;
    }
    return {
      ...before,
      id: block.id,
      type: "block",
      position,
      ...(pick ? { selected: pick.has(block.id) } : {}),
      data,
    } as BlockNode;
  });
  const node = <N extends AnyNode>(
    type: N["type"],
    item: { id: string; width: number | null; height: number | null },
    data: N["data"],
    unchanged: (before: N) => boolean,
    extra: Partial<N> = {},
  ): AnyNode => {
    const before = old.get(item.id);
    const position = where(item.id, before);
    if (
      before?.type === type && !pick && samePos(before.position, position) &&
      unchanged(before as N)
    ) {
      return before;
    }
    return {
      ...before,
      id: item.id,
      type,
      position,
      width: item.width ?? undefined,
      height: item.height ?? undefined,
      ...extra,
      ...(pick ? { selected: pick.has(item.id) } : {}),
      data,
    } as AnyNode;
  };
  const charts = project.charts.map((chart) => {
    const timeline = chart.source === "Timeline" ? inp.timeline : inp.transient;
    return node<ChartNodeT>(
      "chart",
      chart,
      { chart, timeline },
      (b) => b.data.chart === chart && b.data.timeline === timeline,
      // Only the title bar drags the chart: the plot area keeps its own mouse handling.
      { dragHandle: ".chart-title" },
    );
  });
  const tables = project.tables.map((table) =>
    node<TableNodeT>(
      "table",
      table,
      { table },
      (b) => b.data.table === table,
      { dragHandle: ".chart-title" },
    )
  );
  const texts = project.texts.map((text) =>
    node<TextNodeT>("text", text, { text }, (b) => b.data.text === text)
  );
  // A page lies under everything else; only its title tab takes the mouse.
  const pages = project.pages.map((page) =>
    node<PageNodeT>(
      "page",
      page,
      { page },
      (b) => b.data.page === page,
      { zIndex: -1, dragHandle: ".page-head" },
    )
  );
  const next = [...pages, ...blocks, ...charts, ...tables, ...texts];
  return sameList(prev, next) ? prev : next;
}

/** Edges from the wires; React Flow keeps a wire's selection on its edge object. */
export function syncEdges(prev: Edge[], project: Project | undefined): Edge[] {
  const old = new Map(prev.map((e) => [e.id, e]));
  const next = (project?.wires ?? []).map((w): Edge => {
    const before = old.get(w.id);
    if (
      before && before.source === w.from.block &&
      before.sourceHandle === w.from.port && before.target === w.to.block &&
      before.targetHandle === w.to.port &&
      (before.data?.bend ?? null) === (w.bend ?? null)
    ) {
      return before;
    }
    return {
      ...before,
      id: w.id,
      type: "wire",
      source: w.from.block,
      sourceHandle: w.from.port,
      target: w.to.block,
      targetHandle: w.to.port,
      data: { bend: w.bend ?? null },
    };
  });
  return sameList(prev, next) ? prev : next;
}

function sameList<T>(a: readonly T[], b: readonly T[]): boolean {
  return a.length === b.length && a.every((x, i) => x === b[i]);
}
