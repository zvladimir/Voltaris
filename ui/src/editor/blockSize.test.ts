import { assert, assertEquals } from "jsr:@std/assert@1";
import { blockHeight, connectorHeight } from "./blockSize.ts";

Deno.test("an ordinary block is a whole number of grid cells", () => {
  assertEquals(blockHeight(20), 80);
  assertEquals(blockHeight(25), 100);
  assertEquals(blockHeight(10), 80);
});

Deno.test("a connector keeps the usual height for a few pins", () => {
  assertEquals(connectorHeight(2, 20), blockHeight(20));
  assertEquals(connectorHeight(3, 20), blockHeight(20));
});

Deno.test("more pins make a taller block, one cell apart", () => {
  assertEquals(connectorHeight(4, 20), 100);
  assertEquals(connectorHeight(10, 20), 220);
  for (let pins = 1; pins <= 64; pins += 1) {
    assert(connectorHeight(pins, 20) >= blockHeight(20));
  }
});

Deno.test("the height is a whole number of grid cells for any grid", () => {
  for (const gap of [5, 10, 16, 20, 25]) {
    for (const pins of [1, 2, 5, 17, 64]) {
      const h = connectorHeight(pins, gap);
      assert(h % gap === 0, `${pins} pins on a ${gap} px grid: ${h}`);
    }
  }
});
