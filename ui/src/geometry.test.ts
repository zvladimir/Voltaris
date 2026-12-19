import { assert, assertEquals } from "jsr:@std/assert@1";
import {
  crossSection,
  defaultGeometry,
  METRES,
  MM,
  MM2,
  OHM_MM2_PER_M,
  parseSized,
  showSized,
} from "./geometry.ts";

Deno.test("a bare number is in the field's unit, a unit suffix is converted", () => {
  assertEquals(parseSized("1.6", MM), 1.6e-3);
  assertEquals(parseSized("1,6 mm", MM), 1.6e-3);
  assertEquals(parseSized("0.5 cm", MM), 5e-3);
  assertEquals(parseSized("2", METRES), 2);
  assertEquals(parseSized("150 cm", METRES), 1.5);
  assertEquals(parseSized("2.5", MM2), 2.5e-6);
  assertEquals(parseSized("0.25 cm²", MM2), 25e-6);
  assertEquals(parseSized("0.0172", OHM_MM2_PER_M), 1.72e-8);
});

Deno.test("nonsense and foreign units are rejected", () => {
  assertEquals(parseSized("", MM), null);
  assertEquals(parseSized("abc", MM), null);
  assertEquals(parseSized("2 kg", METRES), null);
  assertEquals(parseSized("2 mm", MM2), null);
});

Deno.test("values are shown in the field's own unit", () => {
  assertEquals(showSized(1.6e-3, MM), "1.6");
  assertEquals(showSized(1.5, METRES), "1.5");
  assertEquals(showSized(2.5e-6, MM2), "2.5");
  assertEquals(showSized(1.724e-8, OHM_MM2_PER_M), "0.01724");
});

Deno.test("the area follows the shape", () => {
  const g = defaultGeometry();
  assert(Math.abs(crossSection(g) - Math.PI * 0.8e-3 ** 2) < 1e-12);
  assertEquals(crossSection({ ...g, shape: "Rect" }), 20e-3 * 3e-3);
  assertEquals(crossSection({ ...g, shape: "Area", area: 6e-6 }), 6e-6);
});
