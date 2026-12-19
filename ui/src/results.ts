import type { BlockResult } from "./ipc";
import { formatPercent, formatSI } from "./units";

export type ResultRow = { key: string; value: string };

/** Rows worth showing for a block; `key` is an i18n key suffix (`result.<key>`). */
export function resultRows(r: BlockResult): ResultRow[] {
  const rows: [string, string | null][] = [
    ["v_in", r.v_in != null ? formatSI(r.v_in, "V") : null],
    ["v_out", r.v_out != null ? formatSI(r.v_out, "V") : null],
    ["i_in", r.i_in != null ? formatSI(r.i_in, "A") : null],
    ["i_out", r.i_out != null ? formatSI(r.i_out, "A") : null],
    ["p_in", r.p_in != null ? formatSI(r.p_in, "W") : null],
    ["p_out", r.p_out != null ? formatSI(r.p_out, "W") : null],
    ["p_loss", r.p_loss != null ? formatSI(r.p_loss, "W") : null],
    ["eta", r.eta != null ? formatPercent(r.eta) : null],
  ];
  return rows.flatMap((
    [key, value],
  ) => (value === null ? [] : [{ key, value }]));
}

/** Short one-line summary for the block on the canvas. */
export function resultBadge(r: BlockResult): string[] {
  const parts: string[] = [];
  if (r.v_in != null && r.v_out == null) parts.push(formatSI(r.v_in, "V"));
  if (r.v_out != null) parts.push(formatSI(r.v_out, "V"));
  const i = r.i_out ?? r.i_in;
  if (i != null) parts.push(formatSI(i, "A"));
  const line1 = parts.join(" · ");
  const line2: string[] = [];
  if (r.p_loss != null) line2.push(`Δ ${formatSI(r.p_loss, "W")}`);
  if (r.eta != null) line2.push(`η ${formatPercent(r.eta)}`);
  if (r.p_in != null && r.p_out == null) line2.push(formatSI(r.p_in, "W"));
  return [line1, line2.join(" · ")].filter((l) => l !== "");
}
