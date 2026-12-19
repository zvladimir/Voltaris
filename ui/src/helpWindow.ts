import { isTauri } from "@tauri-apps/api/core";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import i18n from "./i18n";

const HELP_LABEL = "help";
const HELP_PAGE = "index.html";

/** The opening in progress: a second press of the button waits for it instead of making a second window. */
let opening: Promise<void> | null = null;

/**
 * Opens the help in its own window, or brings it to the front when it is open already.
 * Outside the desktop application (a browser for layout work) it opens a tab instead.
 */
export function openHelpWindow(): Promise<void> {
  opening ??= open().finally(() => {
    opening = null;
  });
  return opening;
}

async function open(): Promise<void> {
  if (!isTauri()) {
    window.open(new URL("#help", location.href).href, "voltaris-help");
    return;
  }
  const existing = await WebviewWindow.getByLabel(HELP_LABEL);
  if (existing) {
    await existing.unminimize();
    await existing.setFocus();
    return;
  }
  const win = new WebviewWindow(HELP_LABEL, {
    url: HELP_PAGE,
    title: `${i18n.t("app.title")} — ${i18n.t("manual.title")}`,
    width: 760,
    height: 680,
    minWidth: 360,
    minHeight: 280,
    center: true,
    resizable: true,
  });
  await new Promise<void>((resolve, reject) => {
    void win.once("tauri://created", () => resolve());
    void win.once("tauri://error", (e) =>
      reject(new Error(String((e as { payload?: unknown }).payload ?? e))));
  });
}
