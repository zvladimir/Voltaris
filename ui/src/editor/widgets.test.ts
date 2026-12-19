import { assertEquals } from "jsr:@std/assert@1";
import { newPage, newText, pageOrigin } from "./widgets.ts";

Deno.test("a new page is centred on the view and on the grid", () => {
  assertEquals(pageOrigin({ x: 0, y: 0 }), { x: -200, y: -300 });
  assertEquals(pageOrigin({ x: 1000, y: 500 }), { x: 800, y: 200 });
  assertEquals(pageOrigin({ x: null, y: null }), { x: -200, y: -300 });
});

Deno.test("new widgets get their default size", () => {
  assertEquals(newPage("p", "T"), { id: "p", title: "T", width: 420, height: 594 });
  assertEquals(newText("t", "x").font_size, 14);
});
