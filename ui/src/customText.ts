import type { CustomModel, Table } from "./bindings";

/** The model of a custom block as the text the inspector edits, and back. */
export type CustomText = {
  model: CustomModel;
  params: Record<string, number>;
};

const num = (x: number | null) => String(x ?? 0);

/**
 * One statement per line:
 *
 *     param vset = 5
 *     let vref = vset * min(1, V_in / 0.5)
 *     current out = (V_out - vref) / rout
 *     table eta
 *       x: 0 0.5 1
 *       y: 12 24
 *       z: 0.8 0.9 0.92
 *       z: 0.82 0.93 0.95
 *
 * `#` starts a comment. A table has `x:` (and `y:` for two arguments), then `z:` lines, one per `y`
 * (a single line for one argument).
 */
export function customToText(
  model: CustomModel | null | undefined,
  params: Record<string, number | null>,
): string {
  const lines: string[] = [];
  for (const [k, v] of Object.entries(params)) lines.push(`param ${k} = ${num(v)}`);
  for (const d of model?.defs ?? []) lines.push(`let ${d.name} = ${d.formula}`);
  for (const [port, f] of Object.entries(model?.currents ?? {})) {
    lines.push(`current ${port} = ${f}`);
  }
  for (const [name, t] of Object.entries(model?.tables ?? {})) {
    lines.push(`table ${name}`, `  x: ${t.xs.map(num).join(" ")}`);
    const ys = t.ys ?? [];
    if (ys.length > 0) lines.push(`  y: ${ys.map(num).join(" ")}`);
    const width = t.xs.length;
    for (let j = 0; j < Math.max(ys.length, 1); j++) {
      lines.push(`  z: ${t.values.slice(j * width, (j + 1) * width).map(num).join(" ")}`);
    }
  }
  return lines.join("\n");
}

function numbers(text: string): number[] | null {
  const parts = text.trim().split(/[\s,;]+/).filter((s) => s !== "");
  const values = parts.map(Number);
  return values.every(Number.isFinite) ? values : null;
}

/** Returns an error as `{ line, message }` (line from 1); the core checks the formulas. */
export function textToCustom(
  text: string,
): CustomText | { line: number; message: string } {
  const model: CustomModel = { defs: [], currents: {}, tables: {} };
  const params: Record<string, number> = {};
  let table: { name: string; xs: number[]; ys: number[]; zs: number[][] } | null = null;
  const fail = (line: number, message: string) => ({ line, message });
  const finish = (line: number) => {
    if (!table) return null;
    const { name, xs, ys, zs } = table;
    table = null;
    if (xs.length === 0) return fail(line, "table needs x:");
    if (zs.length !== Math.max(ys.length, 1) || zs.some((z) => z.length !== xs.length)) {
      return fail(line, "table z: needs one line per y with one value per x");
    }
    model.tables![name] = { xs, ys, values: zs.flat() } satisfies Table;
    return null;
  };
  const lines = text.split("\n");
  for (let n = 0; n < lines.length; n++) {
    const line = lines[n].replace(/#.*/, "").trim();
    if (line === "") continue;
    const at = n + 1;
    const rows = /^([xyz]):(.*)$/.exec(line);
    if (rows) {
      if (!table) return fail(at, "x:, y: and z: belong to a table");
      const values = numbers(rows[2]);
      if (values === null || values.length === 0) return fail(at, "numbers expected");
      if (rows[1] === "x") table.xs = values;
      else if (rows[1] === "y") table.ys = values;
      else table.zs.push(values);
      continue;
    }
    const stop = finish(at);
    if (stop) return stop;
    const head = /^(param|let|current)\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.+)$/.exec(line);
    const named = /^table\s+([A-Za-z_][A-Za-z0-9_]*)$/.exec(line);
    if (named) {
      table = { name: named[1], xs: [], ys: [], zs: [] };
    } else if (!head) {
      return fail(at, "expected param, let, current or table");
    } else if (head[1] === "param") {
      const v = Number(head[3]);
      if (!Number.isFinite(v)) return fail(at, "a number expected");
      params[head[2]] = v;
    } else if (head[1] === "let") {
      model.defs!.push({ name: head[2], formula: head[3].trim() });
    } else {
      model.currents![head[2]] = head[3].trim();
    }
  }
  const stop = finish(lines.length);
  return stop ?? { model, params };
}
