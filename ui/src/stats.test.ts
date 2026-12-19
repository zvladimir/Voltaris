import { assertEquals } from "jsr:@std/assert@1";
import { summarize } from "./stats.ts";

Deno.test("summarize gives count, median, p95 and max per series, by name", () => {
  const data = new Map([
    ["b", Array.from({ length: 100 }, (_, i) => 100 - i)],
    ["a", [3.14159]],
    ["empty", []],
  ]);
  assertEquals(summarize(data), [
    { series: "a", count: 1, median: 3.1, p95: 3.1, max: 3.1 },
    { series: "b", count: 100, median: 51, p95: 96, max: 100 },
  ]);
});
