// Table widgets on the schematic: which results they list and how a cell is read and shown.
import type { BlockResult, OpResult, TableColumn, TableWidget } from "./ipc";
import { formatPercent, formatSI } from "./units";

export const COLUMNS: TableColumn[] = [
  "VIn",
  "VOut",
  "IIn",
  "IOut",
  "PIn",
  "POut",
  "PLoss",
  "Eta",
];

export const MAX_COLUMNS = 8;

/** Unit of a column; efficiency is a percentage. */
export function columnUnit(c: TableColumn): "V" | "A" | "W" | "%" {
  return c === "Eta"
    ? "%"
    : c.startsWith("V")
    ? "V"
    : c.startsWith("I")
    ? "A"
    : "W";
}

/** The value of a column in a block's result, `null` when the block has no such quantity. */
export function blockValue(
  c: TableColumn,
  r: BlockResult | undefined,
): number | null {
  if (!r) return null;
  const v = {
    VIn: r.v_in,
    VOut: r.v_out,
    IIn: r.i_in,
    IOut: r.i_out,
    PIn: r.p_in,
    POut: r.p_out,
    PLoss: r.p_loss,
    Eta: r.eta,
  }[c];
  return v ?? null;
}

/** The system row: power from the sources, power into the loads, losses, efficiency. */
export function systemValue(
  c: TableColumn,
  result: OpResult | null | undefined,
): number | null {
  if (!result) return null;
  const s = result.summary;
  switch (c) {
    case "PIn":
      return s.p_sources;
    case "POut":
      return s.p_loads;
    case "PLoss":
      return s.p_loss;
    case "Eta":
      return s.eta ?? null;
    default:
      return null;
  }
}

export function formatCell(c: TableColumn, v: number | null): string {
  if (v === null) return "—";
  return c === "Eta" ? formatPercent(v) : formatSI(v, columnUnit(c));
}

export const hasColumn = (t: TableWidget, c: TableColumn): boolean =>
  t.columns.includes(c);

/** Adds the column at its natural place (columns keep the order of [`COLUMNS`]) or removes it. */
export function toggleColumn(t: TableWidget, c: TableColumn): TableWidget {
  const columns = hasColumn(t, c)
    ? t.columns.filter((x) => x !== c)
    : COLUMNS.filter((x) => x === c || t.columns.includes(x));
  return { ...t, columns };
}

export function toggleBlock(t: TableWidget, id: string): TableWidget {
  return {
    ...t,
    blocks: t.blocks.includes(id)
      ? t.blocks.filter((b) => b !== id)
      : [...t.blocks, id],
  };
}

/** The rows that can be shown: listed blocks that still exist, in the table's order. */
export function visibleBlocks(t: TableWidget, existing: string[]): string[] {
  const have = new Set(existing);
  return t.blocks.filter((id) => have.has(id));
}

export function newTable(
  id: string,
  title: string,
  blocks: string[],
): TableWidget {
  return {
    id,
    title,
    blocks,
    system: true,
    columns: ["VIn", "IIn", "PIn", "PLoss", "Eta"],
    width: 440,
    height: 240,
  };
}
