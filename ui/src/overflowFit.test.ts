import { assertEquals } from "jsr:@std/assert@1";
import { fitCount } from "./overflowFit.ts";

Deno.test("everything is shown when it fits, without the more button", () => {
  assertEquals(fitCount([50, 50, 50], 150, 40), 3);
  assertEquals(fitCount([50, 50, 50], 400, 40), 3);
});

Deno.test("what does not fit goes behind the more button, which takes room too", () => {
  // 100 of room, 40 for the button: only one 50-wide item fits
  assertEquals(fitCount([50, 50, 50], 100, 40), 1);
  assertEquals(fitCount([50, 50, 50], 149, 40), 2);
  assertEquals(fitCount([50, 50, 50], 30, 40), 0);
  assertEquals(fitCount([], 100, 40), 0);
});
