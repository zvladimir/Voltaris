// The rules of the sweep form, apart from the form: what a draft axis is, when it is valid and
// how many calculations it asks for.

import type { Project, SweepAxis } from "./ipc";
import { paramUnit } from "./params";
import { formatQuantity, parseQuantity } from "./units";

/** Same cap as the core (`MAX_CASES` in voltaris-engine runs/sweep.rs); the core checks again
 * with `Sweep::case_count`, the one rule for the count. */
export const MAX_CASES = 10_000;

export type Draft = {
  block: string;
  key: string;
  start: string;
  stop: string;
  step: string;
};

/** An axis with this block id sweeps the project variable named by `key`. */
export const VARIABLES = "00000000-0000-0000-0000-000000000000";

export function unitOf(d: Draft, project: Project): string {
  if (d.block === VARIABLES) {
    return project.variables?.find((v) => v.name === d.key)?.unit ?? "";
  }
  return paramUnit(d.key);
}

export function defaultDraft(project: Project): Draft | null {
  const block = project.blocks.find((b) => Object.keys(b.params).length > 0);
  if (!block) return null;
  const key = Object.keys(block.params)[0];
  const value = block.params[key] ?? 0;
  return {
    block: block.id,
    key,
    start: formatQuantity(value),
    stop: formatQuantity(value * 2 || 1),
    step: formatQuantity(value / 2 || 1),
  };
}

/** Parses the draft into an axis, or null when a field is not a valid number. */
export function toAxis(d: Draft, project: Project): SweepAxis | null {
  const unit = unitOf(d, project);
  const start = parseQuantity(d.start, unit);
  const stop = parseQuantity(d.stop, unit);
  const step = parseQuantity(d.step, unit);
  if (start === null || stop === null || step === null) return null;
  if (step <= 0 || stop < start) return null;
  return { block: d.block, key: d.key, start, stop, step };
}

export function axisCount(a: SweepAxis): number {
  return Math.floor(((a.stop ?? 0) - (a.start ?? 0)) / (a.step ?? 1) + 1e-9) +
    1;
}
