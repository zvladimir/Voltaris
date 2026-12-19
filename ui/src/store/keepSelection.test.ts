import { assertEquals } from "jsr:@std/assert@1";
import { keepSelection } from "./keepSelection.ts";

Deno.test("a selection survives only while its run is in the list", () => {
  const runs = [{ id: "a" }, { id: "b" }];
  assertEquals(keepSelection(runs, "a", "b"), { run: "a", timeline: "b" });
  assertEquals(keepSelection(runs, "gone", "b"), { run: null, timeline: "b" });
  assertEquals(keepSelection(runs, null, "gone"), { run: null, timeline: null });
  assertEquals(keepSelection([], "a", "b"), { run: null, timeline: null });
});
