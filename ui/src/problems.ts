// One shape for every problem the program shows: engine diagnostics, analysis findings,
// formula errors and failed cases. The panels render it; none of them formats numbers itself.

import type {
  CaseResult,
  Diagnostic,
  Finding,
  FormulaDiag,
} from "./ipc";
import { limitUnit } from "./params";
import { formatPercent, formatSI } from "./units";

export type ProblemSeverity = "error" | "warning" | "info";
export type ProblemSource = "engine" | "analysis" | "formula" | "run";

/** A problem ready to show: its text in the user's language, its place and what it is about. */
export type Problem = {
  /** Stable within one list: the source, the code and the place. */
  key: string;
  source: ProblemSource;
  code: string;
  severity: ProblemSeverity;
  block: string | null;
  text: string;
  /** How to fix it; empty until a text is registered for the code. */
  hint: string;
  detail: string | null;
};

/** What a list of problems can be built from. */
export type ProblemSources = {
  diagnostics?: readonly Diagnostic[] | null;
  findings?: readonly Finding[] | null;
  formulaErrors?: readonly FormulaDiag[] | null;
};

type T = (key: string, options?: Record<string, unknown>) => string;

const RANK: Record<ProblemSeverity, number> = { error: 0, warning: 1, info: 2 };

/** Where the hint of each source lives in the texts (`hint.diag.LoadNotSupplied`, …). */
const HINT_FAMILY: Record<ProblemSource, string> = {
  engine: "diag",
  analysis: "finding",
  formula: "formula",
  run: "run",
};

/** The hint of a code, or "" when no hint is written for it. */
function hintOf(t: T, source: ProblemSource, code: string): string {
  return t(`hint.${HINT_FAMILY[source]}.${code}`, { defaultValue: "" });
}

const severity = (s: "Error" | "Warning" | "Info"): ProblemSeverity =>
  s === "Error" ? "error" : s === "Warning" ? "warning" : "info";

/** Numbers of a diagnostic as named i18n parameters (the message keys use them). */
export function diagnosticParams(d: Diagnostic): Record<string, string> {
  // The numbers come by name with their unit; older saved results have only the list.
  const named = Object.entries(d.params ?? {});
  if (named.length > 0) {
    return Object.fromEntries(
      named.map(([name, p]) => [
        name,
        p.unit === "%" ? formatPercent(p.value) : formatSI(p.value, p.unit),
      ]),
    );
  }
  const [a, b, c] = d.values;
  switch (d.code) {
    case "EfficiencyOutOfRange":
      return { vin: formatSI(a, "V"), iout: formatSI(b, "A") };
    case "LoadNotSupplied":
      return {
        v: formatSI(a, "V"),
        requested: formatSI(b, "W"),
        delivered: formatSI(c, "W"),
      };
    case "CurrentLimited":
      return { i: formatSI(a, "A"), limit: formatSI(b, "A") };
    case "HotSwapLockedOut":
      return { v: formatSI(a, "V"), uvlo: formatSI(b, "V") };
    case "ConverterVoutNotPositive":
      return { vout: formatSI(a, "V") };
    case "DemandBeyondSupply":
      return { share: formatPercent(a) };
    default:
      return {};
  }
}

function diagnosticText(t: T, d: Diagnostic): string {
  return t(`diag.${d.code}`, { port: d.port ?? "", ...diagnosticParams(d) });
}

function findingText(t: T, f: Finding): string {
  const [a, b, c] = f.values;
  const key = f.key ?? "";
  const unit = limitUnit(key);
  switch (f.code) {
    case "LimitExceeded":
      return t("finding.LimitExceeded", {
        what: t(`limit.${key}`),
        value: formatSI(a, unit),
        limit: formatSI(b, unit),
      });
    case "LowMargin":
      return t("finding.LowMargin", {
        what: t(`limit.${key}`),
        value: formatSI(a, unit),
        limit: formatSI(b, unit),
        margin: formatPercent(c),
      });
    case "SinglePointOfFailure":
      return t("finding.SinglePointOfFailure", { count: a ?? 0 });
    case "LowEfficiency":
      return t("finding.LowEfficiency", {
        eta: formatPercent(a),
        loss: formatSI(b, "W"),
      });
    case "DominantLoss":
      return t("finding.DominantLoss", {
        share: formatPercent(a),
        loss: formatSI(b, "W"),
      });
    case "ProtectionCoordination":
      return t("finding.ProtectionCoordination", {
        limit: formatSI(a, "A"),
        sum: formatSI(b, "A"),
      });
  }
}

function formulaText(t: T, d: FormulaDiag): string {
  return t(`formula.${d.code}`, { detail: d.detail ?? "", param: d.key });
}

function fromDiagnostic(t: T, d: Diagnostic, i: number): Problem {
  return {
    key: `engine:${d.code}:${d.block ?? ""}:${i}`,
    source: "engine",
    code: d.code,
    severity: severity(d.severity),
    block: d.block,
    text: diagnosticText(t, d),
    hint: hintOf(t, "engine", d.code),
    detail: d.detail,
  };
}

function fromFinding(t: T, f: Finding, i: number): Problem {
  return {
    key: `analysis:${f.code}:${f.block ?? ""}:${i}`,
    source: "analysis",
    code: f.code,
    severity: severity(f.severity),
    block: f.block,
    text: findingText(t, f),
    hint: hintOf(t, "analysis", f.code),
    detail: null,
  };
}

function fromFormula(t: T, d: FormulaDiag, i: number): Problem {
  return {
    key: `formula:${d.code}:${d.block}:${d.key}:${i}`,
    source: "formula",
    code: d.code,
    severity: "error",
    block: d.block,
    text: formulaText(t, d),
    hint: hintOf(t, "formula", d.code),
    detail: d.detail,
  };
}

/**
 * Every problem of a calculation, worst first. Formula problems are shown once: the calculation
 * repeats them as diagnostics with the same codes, so those copies are left out.
 */
export function problems(t: T, sources: ProblemSources): Problem[] {
  const out: Problem[] = [
    ...(sources.formulaErrors ?? []).map((d, i) => fromFormula(t, d, i)),
    ...(sources.diagnostics ?? [])
      .filter((d) => !d.code.startsWith("Formula"))
      .map((d, i) => fromDiagnostic(t, d, i)),
    ...(sources.findings ?? []).map((f, i) => fromFinding(t, f, i)),
  ];
  return out.sort((a, b) => RANK[a.severity] - RANK[b.severity]);
}

/**
 * The problem of one sweep / timeline case: the worker's own message when it failed without a
 * result, otherwise the first error diagnostic of the result.
 */
export function caseProblem(t: T, c: CaseResult): Problem | null {
  if (c.error) {
    const text = t(`sweep.error.${c.error.code}`);
    return {
      key: `run:${c.error.code}`,
      source: "run",
      code: c.error.code,
      severity: "error",
      block: null,
      text: c.error.detail ? `${text}: ${c.error.detail}` : text,
      hint: hintOf(t, "run", c.error.code),
      detail: null,
    };
  }
  const d = c.result?.diagnostics.find((x) => x.severity === "Error");
  return d ? fromDiagnostic(t, d, 0) : null;
}
