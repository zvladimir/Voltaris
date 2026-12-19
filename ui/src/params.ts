import type { BlockKind, Vocabulary } from "./ipc";

/**
 * The parameters (with units) and limits of the block kinds. They live in the model; the window
 * asks once when it starts (`store.init`) and reads them here.
 */
let units: Record<string, string> = {};
let limits: Partial<Record<BlockKind, string[]>> = {};
let limitUnits: Record<string, string> = {};

export function setVocabulary(v: Vocabulary): void {
  units = {};
  limits = {};
  limitUnits = {};
  for (const k of v.kinds) {
    for (const p of k.params) units[p.key] = p.unit;
    limits[k.kind] = k.limits.map((l) => l.key);
    for (const l of k.limits) limitUnits[l.key] = l.unit;
  }
}

/** Unit of a parameter's SI value (empty: a plain number, or a key the model does not know). */
export function paramUnit(key: string): string {
  return units[key] ?? "";
}

/**
 * Unit of a parameter's field: a capacitance is typed and shown in microfarads. The value stays
 * in SI, and any prefix is still accepted ("100n", "100nF").
 */
export function inputUnit(key: string): string {
  const unit = paramUnit(key);
  return unit === "F" ? "µF" : unit;
}

/** Is the block on? A block saved without the switch is on. */
export function isOn(block: { enabled?: boolean }): boolean {
  return block.enabled !== false;
}

/** Unit of a limit key (`i_*` is a current, `p_*` a power, `v_*` a voltage). */
export function limitUnit(key: string): string {
  return limitUnits[key] ?? "";
}

/** Limits that make sense for a kind of block, in display order. */
export function limitsOf(kind: BlockKind): string[] {
  return limits[kind] ?? [];
}

/** Parameter names of a kind that scenarios and ranges usually apply to are all of them. */
export const COMPONENT_CATEGORIES = [
  "Sources",
  "Converters",
  "Loads",
  "Passive",
];
