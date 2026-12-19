import { assertEquals } from "jsr:@std/assert@1";
import { diodeToText, textToDiode } from "./diode.ts";

Deno.test("diode points round-trip as lines", () => {
  const points = [
    { current: 0.01, voltage: 0.55 },
    { current: 1, voltage: 0.75 },
  ];
  assertEquals(diodeToText(points), "0.01 0.55\n1 0.75");
  assertEquals(textToDiode(diodeToText(points)), points);
});

Deno.test("diode points are sorted, comments skipped, junk refused", () => {
  assertEquals(
    textToDiode("# from the datasheet\n1 0.8\n0.1, 0.6\n"),
    [{ current: 0.1, voltage: 0.6 }, { current: 1, voltage: 0.8 }],
  );
  assertEquals(textToDiode(""), []);
  assertEquals(textToDiode("1"), null);
  assertEquals(textToDiode("0 0.5"), null);
  assertEquals(textToDiode("1 0.7\n1 0.8"), null);
  assertEquals(textToDiode("1 x"), null);
});
