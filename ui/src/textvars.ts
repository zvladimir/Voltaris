// References inside text fields: `{vbat}` (a project variable), `{Buck.vout}` (a parameter of a
// block), `{Buck#p_loss}` (a calculation result), `{system#p_loads}` (a total). Names with spaces
// are quoted: `{"Buck 5V".vout}`.
import type { Block, OpResult, Variable } from "./ipc";
import { paramUnit } from "./params";
import { formatPercent, formatQuantity, formatSI } from "./units";

export type Context = {
  variables: Variable[];
  /** Resolved value of each variable (a formula's result), by name. */
  variableValues: Record<string, number | null | undefined>;
  blocks: Block[];
  /** Values of parameters that have formulas, per block id. */
  formulaValues: Record<string, Record<string, number | null>>;
  result: OpResult | null;
};

export type Resolved = { text: string; ok: boolean };

const RESULT_UNITS: Record<string, string> = {
  v_in: "V",
  v_out: "V",
  i_in: "A",
  i_out: "A",
  p_in: "W",
  p_out: "W",
  p_loss: "W",
  eta: "%",
};

const SYSTEM_FIELDS: Record<
  string,
  "p_sources" | "p_loads" | "p_loss" | "eta"
> = {
  p_sources: "p_sources",
  p_loads: "p_loads",
  p_loss: "p_loss",
  eta: "eta",
};

const bad = (inner: string): Resolved => ({ text: `?${inner}`, ok: false });

function show(value: number | null | undefined, unit: string): Resolved | null {
  if (value === null || value === undefined) return null;
  if (unit === "%") return { text: formatPercent(value), ok: true };
  return {
    text: unit ? formatSI(value, unit) : formatQuantity(value),
    ok: true,
  };
}

/** `"Buck 5V".vout` / `Buck#v_out` / `name` into (name, separator, member). */
function split(
  inner: string,
): { name: string; sep: "" | "." | "#"; member: string } | null {
  const quoted = /^"([^"]+)"\s*([.#])\s*(\w+)$/.exec(inner);
  if (quoted) {
    return { name: quoted[1], sep: quoted[2] as "." | "#", member: quoted[3] };
  }
  const plain = /^([^\s.#"{}]+)\s*([.#])\s*(\w+)$/.exec(inner);
  if (plain) {
    return { name: plain[1], sep: plain[2] as "." | "#", member: plain[3] };
  }
  return /^[^\s.#"{}]+$/.test(inner)
    ? { name: inner, sep: "", member: "" }
    : null;
}

/** The text a reference stands for; `ok` is false when it cannot be resolved. */
export function resolveRef(rawInner: string, ctx: Context): Resolved {
  const inner = rawInner.trim();
  const ref = split(inner);
  if (!ref) return bad(inner);

  if (ref.sep === "") {
    const v = ctx.variables.find((x) => x.name === ref.name);
    const value = v ? ctx.variableValues[v.name] ?? v.value : null;
    return (v && show(value, v.unit)) || bad(inner);
  }
  if (ref.name === "system" && ref.sep === "#") {
    const field = SYSTEM_FIELDS[ref.member];
    const value = field && ctx.result ? ctx.result.summary[field] : null;
    return (field &&
      show(
        value,
        RESULT_UNITS[
          field === "p_sources" || field === "p_loads" ? "p_in" : ref.member
        ],
      )) || bad(inner);
  }
  const matches = ctx.blocks.filter((b) => b.name === ref.name);
  if (matches.length !== 1) return bad(inner); // unknown, or several blocks with that name
  const block = matches[0];
  if (ref.sep === ".") {
    const value = ctx.formulaValues[block.id]?.[ref.member] ??
      block.params[ref.member];
    return show(value, paramUnit(ref.member)) || bad(inner);
  }
  const unit = RESULT_UNITS[ref.member];
  const r = ctx.result?.blocks[block.id] as
    | Record<string, number | null | undefined>
    | undefined;
  return (unit && show(r?.[ref.member], unit)) || bad(inner);
}

/** Everything that can be referenced, for a picker: variables, parameters and results. */
export function referenceNames(ctx: Pick<Context, "variables" | "blocks">): {
  variables: string[];
  parameters: string[];
  results: string[];
} {
  const q = (name: string) => (/^[^\s.#"{}]+$/.test(name) ? name : `"${name}"`);
  return {
    variables: ctx.variables.map((v) => v.name),
    parameters: ctx.blocks.flatMap((b) =>
      Object.keys(b.params).map((k) => `${q(b.name)}.${k}`)
    ),
    results: [
      ...Object.keys(SYSTEM_FIELDS).map((f) => `system#${f}`),
      ...ctx.blocks.flatMap((b) =>
        Object.keys(RESULT_UNITS).map((f) => `${q(b.name)}#${f}`)
      ),
    ],
  };
}
