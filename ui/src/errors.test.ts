import { assertEquals } from "jsr:@std/assert@1";
import en from "./locales/en.json" with { type: "json" };
import { describeError, ERROR_CODES, isCoreError } from "./errors.ts";

Deno.test("every error code of the core has an English text", () => {
  // An error may have plural forms (`NetlistFormulas_one`, `NetlistFormulas_other`).
  const plural = /_(zero|one|two|few|many|other)$/;
  const texts = new Set(
    Object.keys(en.error as Record<string, string>).map((k) => k.replace(plural, "")),
  );
  const missing = Object.keys(ERROR_CODES).filter((c) => !texts.has(c));
  assertEquals(missing, []);
  const unused = [...texts].filter((c) => !(c in ERROR_CODES));
  assertEquals(unused, []);
});

Deno.test("an error is described from its code and parameters", () => {
  const t = (key: string, params: Record<string, string>) =>
    `${key}(${Object.entries(params).map(([k, v]) => `${k}=${v}`).join(",")})`;
  assertEquals(
    describeError(
      { code: "UnknownPort", params: { block: "b1", port: "in" } },
      t,
    ),
    "error.UnknownPort(block=b1,port=in)",
  );
  // Errors of Tauri itself are plain text.
  assertEquals(describeError("command not found", t), "command not found");
  assert(!isCoreError({ code: "NotACode", params: {} }));
});

function assert(condition: boolean) {
  assertEquals(condition, true);
}
