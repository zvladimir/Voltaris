import { assertAlmostEquals, assertEquals } from "jsr:@std/assert@1";
import { formatField, parseQuantity } from "./units.ts";

Deno.test("a number without a suffix is in the unit of the field", () => {
  assertAlmostEquals(parseQuantity("10", "µF")!, 1e-5);
  assertAlmostEquals(parseQuantity("10", "F")!, 10);
  assertAlmostEquals(parseQuantity("10", "A")!, 10);
});

Deno.test("any prefix of the same base unit is accepted", () => {
  assertAlmostEquals(parseQuantity("100n", "µF")!, 100e-9);
  assertAlmostEquals(parseQuantity("100nF", "µF")!, 100e-9);
  assertAlmostEquals(parseQuantity("0.01mF", "µF")!, 1e-5);
  assertAlmostEquals(parseQuantity("1uF", "F")!, 1e-6);
  assertAlmostEquals(parseQuantity("1µ", "F")!, 1e-6);
});

Deno.test("another unit is still refused, and % works", () => {
  assertEquals(parseQuantity("10V", "µF"), null);
  assertAlmostEquals(parseQuantity("90%", "")!, 0.9);
});

Deno.test("values are shown in the unit of the field", () => {
  assertEquals(formatField(1e-5, "µF"), "10");
  assertEquals(formatField(1e-5, "F"), "0.00001");
  assertEquals(formatField(null, "µF"), "");
});
