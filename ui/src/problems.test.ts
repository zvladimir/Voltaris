import { assert, assertEquals } from "jsr:@std/assert@1";
import type { CaseResult, Diagnostic, Finding } from "./ipc.ts";
import { caseProblem, problems } from "./problems.ts";

const t = (key: string, options?: Record<string, unknown>) =>
  options && Object.keys(options).length > 0
    ? `${key} ${JSON.stringify(options)}`
    : key;

const diag = (over: Partial<Diagnostic>): Diagnostic => ({
  severity: "Warning",
  code: "EfficiencySingleCurve",
  block: null,
  port: null,
  values: [],
  detail: null,
  ...over,
});

Deno.test("a diagnostic becomes a problem with its numbers", () => {
  const d = diag({
    code: "LoadNotSupplied",
    severity: "Error",
    block: "b",
    values: [1, 2, 3],
  });
  const [p] = problems(t, { diagnostics: [d] });
  assertEquals(p.severity, "error");
  assertEquals(p.block, "b");
  assert(p.text.startsWith("diag.LoadNotSupplied"));
  assert(p.text.includes("requested"));
  assert(p.hint.startsWith("hint.diag.LoadNotSupplied"));
});

Deno.test("named numbers keep their names and units", () => {
  const d = diag({
    code: "CurrentLimited",
    values: [1.5, 2],
    params: {
      i: { value: 1.5, unit: "A" },
      limit: { value: 2, unit: "A" },
    },
  });
  const [p] = problems(t, { diagnostics: [d] });
  assert(p.text.includes('"i":"1.5 A"'));
  assert(p.text.includes('"limit":"2 A"'));
});

Deno.test("formula problems are shown once, not again as diagnostics", () => {
  const formula = { block: "b", key: "power", code: "Parse" as const, detail: "x" };
  const repeated = diag({ code: "FormulaParse", block: "b" });
  const rows = problems(t, {
    formulaErrors: [formula],
    diagnostics: [repeated],
  });
  assertEquals(rows.map((r) => r.source), ["formula"]);
});

Deno.test("findings keep their severity and come worst first", () => {
  const finding = (
    severity: Finding["severity"],
    code: Finding["code"],
  ): Finding => ({ severity, code, block: "b", key: null, values: [] });
  const rows = problems(t, {
    findings: [
      finding("Info", "DominantLoss"),
      finding("Warning", "LowEfficiency"),
    ],
  });
  assertEquals(rows.map((r) => r.severity), ["warning", "info"]);
});

Deno.test("a case shows the translated diagnostic, or the worker's message", () => {
  const c = (over: Partial<CaseResult>): CaseResult => ({
    values: [],
    state: "Failed",
    attempts: 1,
    error: null,
    result: null,
    ...over,
  });
  assertEquals(
    caseProblem(t, c({ error: { code: "WorkerFailed", detail: "worker died" } }))
      ?.text,
    "sweep.error.WorkerFailed: worker died",
  );
  assert(
    caseProblem(t, c({ error: { code: "WorkerFailed", detail: null } }))
      ?.hint.startsWith("hint.run.WorkerFailed"),
  );
  const withResult = caseProblem(t, c({
    result: {
      blocks: {},
      summary: { p_sources: 0, p_loads: 0, p_loss: 0, eta: null },
      diagnostics: [diag({ code: "SimulationFailed", severity: "Error" })],
      attempts: 1,
      elapsed_ms: 1,
    },
  }));
  assert(withResult?.text.startsWith("diag.SimulationFailed"));
});
