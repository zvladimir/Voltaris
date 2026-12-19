import { assertEquals } from "jsr:@std/assert@1";
import { searchLibrary } from "./catalog.ts";
import type { LibraryEntry } from "./ipc.ts";

const entry = (
  id: string,
  en: string,
  category: string,
  ru?: string,
): LibraryEntry => ({
  origin: "Builtin",
  component: {
    id,
    version: 1,
    name: ru ? { en, ru } : { en },
    category,
    kind: "Load",
    params: {},
    formulas: {},
    limits: {},
    limit_formulas: {},
    diode_points: [],
    ranges: {},
    curves: [],
    custom: null,
    ports: [],
    geometry: null,
    datasheet: null,
    note: null,
  },
});

const lib = [
  entry("a", "LDO 3.3 V", "Converters", "LDO 3.3 В"),
  entry("b", "Buck 5 V", "Converters"),
  entry("c", "MCU 3.3 V", "Loads"),
  entry("d", "Constant-power load", "Loads"),
];
const ids = (q: string, lang = "en") =>
  searchLibrary(lib, q, lang).map((e) => e.component.id);

Deno.test("empty query keeps everything in order", () => {
  assertEquals(ids("  "), ["a", "b", "c", "d"]);
});

Deno.test("every word must match, case does not matter", () => {
  assertEquals(ids("3.3"), ["a", "c"]);
  assertEquals(ids("ldo 3.3"), ["a"]);
  assertEquals(ids("BUCK"), ["b"]);
  assertEquals(ids("nothing"), []);
});

Deno.test("names that start with the query come first, then category matches", () => {
  assertEquals(ids("load"), ["d", "c"]); // "Constant-power load" contains it, MCU only by category
  assertEquals(ids("conv"), ["a", "b"]); // category only, library order
});

Deno.test("searches the name in the UI language", () => {
  assertEquals(ids("в", "ru"), ["a"]);
});
