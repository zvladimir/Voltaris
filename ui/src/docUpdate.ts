// Applies the updates the core sends after each command (see `voltaris_core::DocUpdate`): the
// whole state, or a patch on top of the previous update. Everything a patch does not touch keeps
// its identity, so selectors and memoised components see that it did not change.

import type { DocPatch, Pos, ProjectPatch } from "./bindings";
import type { DocState, DocUpdate, Project } from "./ipc";

/**
 * The new state; `"stale"` for an update older than the state (it came late: ignore it);
 * `"resync"` when updates went missing (ask the core for the whole state).
 */
export function applyUpdate(
  doc: DocState | null,
  update: DocUpdate,
): DocState | "stale" | "resync" {
  if (update.Full) return update.Full;
  const patch = update.Patch;
  if (doc === null) return "resync";
  if (patch.base !== doc.seq) return patch.seq <= doc.seq ? "stale" : "resync";
  return applyPatch(doc, patch);
}

/**
 * Every scalar field of the patch replaces the one of the state, whatever fields there are: a
 * field added in the core arrives here without an edit. Only the parts with their own rule are
 * named (the project, the calculation, the formulas).
 */
function applyPatch(doc: DocState, p: DocPatch): DocState {
  const { base: _base, project, result, formulas, ...scalars } = p;
  return {
    ...doc,
    ...scalars,
    project: patchProject(doc.project, project),
    ...(result ? { result: result.result, findings: result.findings } : {}),
    ...(formulas
      ? {
        formula_values: formulas.values,
        variable_values: formulas.variable_values,
        formula_errors: formulas.errors,
      }
      : {}),
  };
}

/** Fields of a project patch with a rule of their own; every other one is a whole list. */
const KEYED = ["blocks", "wires"] as const;

/**
 * The project with the patch applied; untouched lists and items are the same objects. Blocks and
 * wires come as changed items plus removed ids, the layout as moved places; any other field is a
 * whole list that replaces the old one when it is not `null` (so a collection added in the core
 * needs no edit here).
 */
export function patchProject(project: Project, p: ProjectPatch): Project {
  if (changesNothing(p)) return project;
  const out: Record<string, unknown> = { ...project };
  for (const [key, value] of Object.entries(p)) {
    if (key.startsWith("removed_") || key === "layout") continue;
    if ((KEYED as readonly string[]).includes(key)) continue;
    if (value !== null) out[key] = value;
  }
  // The core always sends every field; the generated types only mark serde defaults optional.
  out.blocks = upsert(
    project.blocks,
    p.blocks as Project["blocks"],
    p.removed_blocks,
  );
  out.wires = upsert(project.wires, p.wires, p.removed_wires);
  out.layout = patchLayout(project.layout, p.layout, p.removed_layout);
  return out as Project;
}

function changesNothing(p: ProjectPatch): boolean {
  return Object.values(p).every((value) =>
    value === null || (Array.isArray(value) && value.length === 0)
  );
}

/**
 * Removes `removed` and puts `items` in place, keeping the list sorted by id as the core does
 * (lowercase UUID strings sort like the UUIDs).
 */
export function upsert<T extends { id: string }>(
  list: T[],
  items: T[],
  removed: string[],
): T[] {
  if (items.length === 0 && removed.length === 0) return list;
  const gone = new Set(removed);
  const out = gone.size > 0
    ? list.filter((x) => !gone.has(x.id))
    : list.slice();
  for (const item of items) {
    let lo = 0;
    let hi = out.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (out[mid].id < item.id) lo = mid + 1;
      else hi = mid;
    }
    if (lo < out.length && out[lo].id === item.id) out[lo] = item;
    else out.splice(lo, 0, item);
  }
  return out;
}

function patchLayout(
  layout: Project["layout"],
  moved: [string, Pos][],
  removed: string[],
): Project["layout"] {
  if (moved.length === 0 && removed.length === 0) return layout;
  const out = { ...layout };
  for (const id of removed) delete out[id];
  for (const [id, pos] of moved) out[id] = pos;
  return out;
}
