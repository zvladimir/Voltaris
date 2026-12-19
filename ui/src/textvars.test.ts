import { assertEquals } from "jsr:@std/assert@1";
import { type Context, referenceNames, resolveRef } from "./textvars.ts";
import type { Block, OpResult } from "./ipc.ts";
import { setVocabulary } from "./params.ts";

// The units come from the core when the window starts; the test gives the ones it uses.
setVocabulary({
  kinds: [{
    kind: "Converter",
    params: [{ key: "vout", unit: "V" }, { key: "efficiency", unit: "" }],
    limits: [],
  }],
});

const block = (
  id: string,
  name: string,
  params: Record<string, number>,
): Block => ({
  id,
  kind: "Converter",
  name,
  ports: [],
  params,
  curves: [],
  formulas: {},
  limits: {},
  limit_formulas: {},
  diode_points: [],
  ranges: {},
  component: null,
  profile: null,
  custom: null,
  geometry: null,
  group: null,
  twin: null,
  enabled: true,
});

const ctx: Context = {
  variables: [{ name: "vbat", value: 14.8, unit: "V" }, {
    name: "k",
    value: 0.25,
    unit: "",
  }],
  blocks: [
    block("b1", "Buck", { vout: 5, efficiency: 0.9 }),
    block("b2", "Buck 5V", { vout: 5 }),
    block("b3", "Dup", {}),
    block("b4", "Dup", {}),
  ],
  variableValues: { vbat: 12 },
  formulaValues: { b1: { vout: 4.5 } },
  result: {
    blocks: {
      b1: {
        v_in: 14.4,
        v_out: 5,
        i_in: 0.58,
        i_out: null,
        p_in: 8.4,
        p_out: 7.5,
        p_loss: 0.9,
        eta: 0.9,
      },
    },
    summary: { p_sources: 9, p_loads: 7.5, p_loss: 1.5, eta: 0.83 },
    diagnostics: [],
    attempts: 1,
    elapsed_ms: 1,
  } as unknown as OpResult,
};

Deno.test("variables are shown with their unit and resolved value", () => {
  // 12 is the resolved value of a formula; the stored number is only a fallback.
  assertEquals(resolveRef("vbat", ctx), { text: "12 V", ok: true });
  assertEquals(resolveRef(" k ", ctx), { text: "0.25", ok: true });
});

Deno.test("block parameters use the value of a formula when there is one", () => {
  assertEquals(
    resolveRef("Buck.vout", ctx),
    { text: "4.5 V", ok: true },
    "formula value wins",
  );
  assertEquals(resolveRef('"Buck 5V".vout', ctx), { text: "5 V", ok: true });
  assertEquals(resolveRef("Buck.efficiency", ctx), { text: "0.9", ok: true });
});

Deno.test("results and system totals", () => {
  assertEquals(resolveRef("Buck#p_loss", ctx), { text: "900 mW", ok: true });
  assertEquals(resolveRef("Buck#eta", ctx), { text: "90.0 %", ok: true });
  assertEquals(resolveRef("system#p_loads", ctx), { text: "7.5 W", ok: true });
  assertEquals(resolveRef("system#eta", ctx), { text: "83.0 %", ok: true });
});

Deno.test("what cannot be resolved is marked", () => {
  for (
    const inner of [
      "nope",
      "Ghost.vout",
      "Buck.nope",
      "Buck#i_out",
      "Buck#nope",
      "Dup.vout",
      '"Buck 5V"#v_in',
      "a b",
      "system#nope",
    ]
  ) {
    assertEquals(resolveRef(inner, ctx).ok, false, inner);
  }
  assertEquals(resolveRef("nope", ctx).text, "?nope");
});

Deno.test("reference names quote blocks with spaces", () => {
  const names = referenceNames(ctx);
  assertEquals(names.variables, ["vbat", "k"]);
  assertEquals(names.parameters.includes('"Buck 5V".vout'), true);
  assertEquals(names.parameters.includes("Buck.vout"), true);
  assertEquals(names.results.includes("system#p_loss"), true);
  assertEquals(names.results.includes('"Buck 5V"#eta'), true);
});
