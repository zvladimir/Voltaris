// Text forms of load profiles for editing, and small helpers. The core validates and draws them.
import type { LoadProfile, ProfileQuantity, ProfileShape } from "./ipc";
import { formatQuantity, parseQuantity } from "./units";

export const unitOf = (
  q: ProfileQuantity,
): string => (q === "Power" ? "W" : "A");

type Table = Extract<ProfileShape, { Table: unknown }>["Table"]["points"];
type States = Extract<ProfileShape, { States: unknown }>["States"];

/** Table as lines `time value`, e.g. `0 0.5` / `2s 3W`. */
export function tableToText(points: Table): string {
  return points.map((p) => `${formatQuantity(p.t)} ${formatQuantity(p.value)}`)
    .join("\n");
}

export function textToTable(text: string, unit: string): Table | null {
  const points: Table = [];
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    const parts = line.trim().split(/[\s;,]+/);
    if (parts.length !== 2) return null;
    const t = parseQuantity(parts[0], "s");
    const value = parseQuantity(parts[1], unit);
    if (t === null || value === null) return null;
    points.push({ t, value });
  }
  return points.length > 0 ? points : null;
}

/** States as lines `name = value`. */
export function statesToText(states: States["states"]): string {
  return states.map((s) => `${s.name} = ${formatQuantity(s.value)}`).join("\n");
}

export function textToStates(
  text: string,
  unit: string,
): States["states"] | null {
  const states: States["states"] = [];
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    const [name, value, ...extra] = line.split("=");
    const v = value === undefined ? null : parseQuantity(value, unit);
    if (extra.length > 0 || name.trim() === "" || v === null) return null;
    if (states.some((s) => s.name === name.trim())) return null;
    states.push({ name: name.trim(), value: v });
  }
  return states.length > 0 ? states : null;
}

/** Sequence as lines `name duration`, e.g. `sleep 2s`. */
export function sequenceToText(
  sequence: States["sequence"],
  states: States["states"],
): string {
  return sequence.map((s) =>
    `${states[s.state]?.name ?? "?"} ${formatQuantity(s.duration)}`
  ).join("\n");
}

export function textToSequence(
  text: string,
  states: States["states"],
): States["sequence"] | null {
  const sequence: States["sequence"] = [];
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    const m = /^(.*\S)\s+(\S+)$/.exec(line.trim());
    if (!m) return null;
    const state = states.findIndex((s) => s.name === m[1].trim());
    const duration = parseQuantity(m[2], "s");
    if (state < 0 || duration === null) return null;
    sequence.push({ state, duration });
  }
  return sequence.length > 0 ? sequence : null;
}

/** A horizon that shows the profile once (ten periods of a periodic one); mirrors the core. */
export function naturalHorizon(p: LoadProfile): number {
  const s = p.shape;
  let h = 1;
  if (s.Table) h = s.Table.points[s.Table.points.length - 1]?.t ?? 1;
  else if (s.Periodic) {
    h = (s.Periodic.delay ?? 0) + 10 * (s.Periodic.period ?? 1);
  } else if (s.States) {
    const one = s.States.sequence.reduce((a, x) => a + (x.duration ?? 0), 0);
    h = s.States.repeat ? 3 * one : one;
  }
  return h > 0 ? h : 1;
}

export function newProfile(quantity: ProfileQuantity): LoadProfile {
  return {
    id: crypto.randomUUID(),
    name: "",
    quantity,
    shape: { Constant: { value: 1 } },
  };
}

export type ShapeKind = "Constant" | "Table" | "Periodic" | "States";
export const KINDS: ShapeKind[] = ["Constant", "Table", "Periodic", "States"];

export const kindOf = (s: ProfileShape): ShapeKind =>
  s.Table
    ? "Table"
    : s.Periodic
    ? "Periodic"
    : s.States
    ? "States"
    : "Constant";

/** A reasonable first shape when the user switches the kind. */
export function defaultShape(
  kind: ShapeKind,
  quantity: ProfileQuantity,
): ProfileShape {
  const low = quantity === "Power" ? 0.1 : 0.01;
  const high = quantity === "Power" ? 1 : 0.1;
  switch (kind) {
    case "Constant":
      return { Constant: { value: high } };
    case "Table":
      return {
        Table: {
          points: [{ t: 0, value: low }, { t: 1, value: high }, {
            t: 2,
            value: low,
          }],
          interpolation: "Linear",
        },
      };
    case "Periodic":
      return { Periodic: { period: 1, duty: 0.2, low, high, delay: 0 } };
    case "States":
      return {
        States: {
          states: [{ name: "sleep", value: low }, {
            name: "active",
            value: high,
          }],
          sequence: [{ state: 0, duration: 2 }, { state: 1, duration: 1 }],
          repeat: true,
        },
      };
  }
}
