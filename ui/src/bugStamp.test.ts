import { assertEquals } from "jsr:@std/assert@1";
import { bugStamp } from "./bugStamp.ts";

Deno.test("the folder name of a report is the local date and time", () => {
  assertEquals(bugStamp(new Date(2026, 10, 3, 9, 5)), "2026-11-03_09-05");
  assertEquals(bugStamp(new Date(2026, 11, 31, 23, 59)), "2026-12-31_23-59");
});
