import { assertEquals } from "jsr:@std/assert@1";
import { parseShow } from "./showCommand.ts";

Deno.test("the show field of ui_view is read into a command", () => {
  assertEquals(parseShow("tip:Buck"), { kind: "tip", block: "Buck" });
  assertEquals(parseShow("close-window"), { kind: "close-window" });
  assertEquals(parseShow("more"), { kind: "more" });
  assertEquals(parseShow("export"), { kind: "export" });
  assertEquals(parseShow("settings"), { kind: "panel", settings: true });
  assertEquals(parseShow("close"), { kind: "panel", settings: false });
});

Deno.test("export-to keeps colons in the path and defaults the scale", () => {
  assertEquals(parseShow("export-to:page:2:C:/out/a.png"), {
    kind: "export-to",
    which: "page",
    scale: 2,
    path: "C:/out/a.png",
  });
  assertEquals(parseShow("export-to:all:x:/tmp/a.svg"), {
    kind: "export-to",
    which: "all",
    scale: 1,
    path: "/tmp/a.svg",
  });
});
