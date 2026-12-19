import { assertEquals } from "jsr:@std/assert@1";
import { type KeyInput, shortcutFor, shortcutLabel, type ShortcutId } from "./shortcuts.ts";

const key = (k: string, mods: Partial<KeyInput> = {}): KeyInput => ({
  key: k,
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

/** The key event a label such as "Ctrl+Shift+S" describes. */
function pressing(label: string): KeyInput {
  const parts = label.split("+");
  return key(parts[parts.length - 1], {
    ctrlKey: parts.includes("Ctrl"),
    shiftKey: parts.includes("Shift"),
  });
}

Deno.test("every label shown next to a command runs that command", () => {
  const ids: ShortcutId[] = [
    "calculate", "bugReport", "undo", "redo", "cloneGroup", "group", "ungroup", "save",
    "saveAs", "open", "new",
  ];
  for (const id of ids) {
    const label = shortcutLabel(id);
    assertEquals(label !== undefined, true, id);
    assertEquals(shortcutFor(pressing(label!), false), id, label);
  }
});

Deno.test("Shift and Alt pick the other command of the same key", () => {
  assertEquals(shortcutFor(key("z", { ctrlKey: true }), false), "undo");
  assertEquals(shortcutFor(key("Z", { ctrlKey: true, shiftKey: true }), false), "redo");
  assertEquals(shortcutFor(key("b", { ctrlKey: true }), false), "toggleLeft");
  assertEquals(shortcutFor(key("b", { ctrlKey: true, altKey: true }), false), "toggleRight");
  assertEquals(shortcutFor(key("d", { metaKey: true }), false), "duplicate");
});

Deno.test("text fields keep their own editing keys but not the file ones", () => {
  assertEquals(shortcutFor(key("z", { ctrlKey: true }), true), null);
  assertEquals(shortcutFor(key("Delete"), true), null);
  assertEquals(shortcutFor(key("s", { ctrlKey: true }), true), "save");
  assertEquals(shortcutFor(key("F5"), true), "calculate");
  assertEquals(shortcutFor(key("Delete"), false), "delete");
});
