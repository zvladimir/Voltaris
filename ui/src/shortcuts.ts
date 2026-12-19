// The keyboard shortcuts of the window, in one table: the keys that run a command and the label
// that is shown next to it come from the same row, so they cannot disagree.

export type ShortcutId =
  | "calculate"
  | "help"
  | "delete"
  | "quickAdd"
  | "bugReport"
  | "toggleRight"
  | "toggleLeft"
  | "selectAll"
  | "undo"
  | "redo"
  | "copy"
  | "cut"
  | "paste"
  | "duplicate"
  | "cloneGroup"
  | "group"
  | "ungroup"
  | "save"
  | "saveAs"
  | "open"
  | "new";

type Row = {
  id: ShortcutId;
  /** `e.key`, lowercase. */
  key: string;
  /** Ctrl (or Cmd) must be held. */
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  /** Also works while a text field has the focus (text fields keep their own copy, undo, ...). */
  inText?: boolean;
  /** What the window shows next to the command; the first row of an id is the one shown. */
  label?: string;
};

/** Rows are tried in order: the ones that need Shift or Alt come before the plain ones. */
const ROWS: Row[] = [
  { id: "calculate", key: "f5", inText: true, label: "F5" },
  { id: "help", key: "f1", inText: true, label: "F1" },
  { id: "delete", key: "delete", label: "Del" },
  { id: "delete", key: "backspace" },
  { id: "quickAdd", key: "k", ctrl: true, inText: true, label: "Ctrl+K" },
  { id: "bugReport", key: "b", ctrl: true, shift: true, inText: true, label: "Ctrl+Shift+B" },
  { id: "toggleRight", key: "b", ctrl: true, alt: true, inText: true, label: "Ctrl+Alt+B" },
  { id: "toggleLeft", key: "b", ctrl: true, inText: true, label: "Ctrl+B" },
  { id: "selectAll", key: "a", ctrl: true, label: "Ctrl+A" },
  { id: "redo", key: "z", ctrl: true, shift: true },
  { id: "undo", key: "z", ctrl: true, label: "Ctrl+Z" },
  { id: "redo", key: "y", ctrl: true, label: "Ctrl+Y" },
  { id: "copy", key: "c", ctrl: true, label: "Ctrl+C" },
  { id: "cut", key: "x", ctrl: true, label: "Ctrl+X" },
  { id: "paste", key: "v", ctrl: true, label: "Ctrl+V" },
  { id: "cloneGroup", key: "d", ctrl: true, shift: true, label: "Ctrl+Shift+D" },
  { id: "duplicate", key: "d", ctrl: true, label: "Ctrl+D" },
  { id: "ungroup", key: "g", ctrl: true, shift: true, label: "Ctrl+Shift+G" },
  { id: "group", key: "g", ctrl: true, label: "Ctrl+G" },
  { id: "saveAs", key: "s", ctrl: true, shift: true, inText: true, label: "Ctrl+Shift+S" },
  { id: "save", key: "s", ctrl: true, inText: true, label: "Ctrl+S" },
  { id: "open", key: "o", ctrl: true, inText: true, label: "Ctrl+O" },
  { id: "new", key: "n", ctrl: true, inText: true, label: "Ctrl+N" },
];

/** The part of a key event that picks a shortcut. */
export type KeyInput = {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
};

/** The shortcut a key press is, or `null`. `typing`: a text field has the focus. */
export function shortcutFor(e: KeyInput, typing: boolean): ShortcutId | null {
  const ctrl = e.ctrlKey || e.metaKey;
  const key = e.key.toLowerCase();
  for (const row of ROWS) {
    if (row.key !== key || !!row.ctrl !== ctrl) continue;
    // A row that names Shift or Alt needs it; one that does not accepts the key either way.
    if (row.shift && !e.shiftKey) continue;
    if (row.alt && !e.altKey) continue;
    if (typing && !row.inText) continue;
    return row.id;
  }
  return null;
}

/** The label of a shortcut, as shown next to its command. */
export function shortcutLabel(id: ShortcutId): string | undefined {
  return ROWS.find((r) => r.id === id && r.label)?.label;
}

/** Whether the event came from a place where typing goes (a field, a select, editable text). */
export function isTyping(target: EventTarget | null): boolean {
  return target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    (target instanceof HTMLElement && target.isContentEditable);
}
