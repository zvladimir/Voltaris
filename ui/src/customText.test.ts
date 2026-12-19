import { assertEquals } from "jsr:@std/assert@1";
import { customToText, textToCustom } from "./customText.ts";

Deno.test("a custom model survives the trip through text", () => {
  const text = [
    "param vset = 5",
    "let vref = vset * 2",
    "current out = (V_out - vref) / 0.01",
    "table eta",
    "  x: 0 1",
    "  y: 12 24",
    "  z: 0.7 0.9",
    "  z: 0.8 1",
  ].join("\n");
  const parsed = textToCustom(text);
  if ("line" in parsed) throw new Error(parsed.message);
  assertEquals(parsed.params, { vset: 5 });
  assertEquals(parsed.model.tables!.eta.values, [0.7, 0.9, 0.8, 1]);
  assertEquals(customToText(parsed.model, parsed.params), text);
});

Deno.test("mistakes are reported with their line", () => {
  assertEquals(textToCustom("param a = x"), { line: 1, message: "a number expected" });
  assertEquals(textToCustom("let a = 1\nnonsense").valueOf(), {
    line: 2,
    message: "expected param, let, current or table",
  });
  assertEquals(
    textToCustom("table t\n x: 1 2\n z: 1"),
    { line: 3, message: "table z: needs one line per y with one value per x" },
  );
});
