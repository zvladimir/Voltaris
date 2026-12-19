import { assertEquals } from "jsr:@std/assert@1";
import { validPort } from "./mcpPort";

Deno.test("a port is a whole number from 1024 to 65535", () => {
  assertEquals(validPort("7424"), 7424);
  assertEquals(validPort("65535"), 65535);
  assertEquals(validPort("1024"), 1024);
  assertEquals(validPort("1023"), null);
  assertEquals(validPort("65536"), null);
  assertEquals(validPort("80"), null);
  assertEquals(validPort("74a4"), null);
  assertEquals(validPort(""), null);
});
