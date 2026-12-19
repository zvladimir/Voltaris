// The `show` field of a `ui_view` request (MCP) is a small text protocol; this reads it.

/** What the `show` field of a `ui_view` request asks for. */
export type ShowCommand =
  | { kind: "tip"; block: string }
  | { kind: "close-window" }
  | { kind: "more" }
  | { kind: "export" }
  | { kind: "export-to"; which: string; scale: number; path: string }
  /** Any other text: the settings dialog when it says "settings", else everything closed. */
  | { kind: "panel"; settings: boolean };

export function parseShow(show: string): ShowCommand {
  if (show.startsWith("tip:")) return { kind: "tip", block: show.slice(4) };
  if (show === "close-window") return { kind: "close-window" };
  if (show === "more") return { kind: "more" };
  if (show === "export") return { kind: "export" };
  if (show.startsWith("export-to:")) {
    // `export-to:<all|page>:<scale>:<path>`; a path may hold colons (Windows).
    const [, which, scale, ...rest] = show.split(":");
    return {
      kind: "export-to",
      which,
      scale: Number(scale) || 1,
      path: rest.join(":"),
    };
  }
  return { kind: "panel", settings: show === "settings" };
}
