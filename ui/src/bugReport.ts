// "Capture bug": keeps what is needed to understand a bug in the folder `bugs/<date>_<time>/`
// next to the program (the project, the tail of the interface log, a screenshot, one line from
// the user). Nothing is sent anywhere. The writing is done by `capture_bug` in src-tauri.

import { toPng } from "html-to-image";
import { create } from "zustand";
import * as ipc from "./ipc";
import { log } from "./diag";
import { bugStamp } from "./bugStamp";
import i18n from "./i18n";

type BugState = {
  /** The dialog is open; the screenshot (base64 PNG) was taken before it opened. */
  open: boolean;
  stamp: string;
  screenshot: string | null;
  busy: boolean;
  /** The line at the bottom of the screen: where the report went, or what failed. */
  notice: string | null;
  noticeIsError: boolean;
};

export const useBugReport = create<BugState>(() => ({
  open: false,
  stamp: "",
  screenshot: null,
  busy: false,
  notice: null,
  noticeIsError: false,
}));

let noticeTimer: number | undefined;

function say(notice: string, isError: boolean) {
  useBugReport.setState({ notice, noticeIsError: isError });
  clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(
    () => useBugReport.setState({ notice: null }),
    isError ? 12000 : 6000,
  );
}

/** A screenshot of the window as base64 PNG, or `null` when it cannot be made. */
async function takeScreenshot(): Promise<string | null> {
  try {
    const url = await toPng(document.documentElement, {
      cacheBust: false,
      pixelRatio: 1,
    });
    return url.slice(url.indexOf(",") + 1);
  } catch (e) {
    log("error", { where: "screenshot", text: String(e) });
    return null;
  }
}

/** Takes the screenshot first (so the dialog is not in it), then opens the dialog. */
export async function openBugReport() {
  const st = useBugReport.getState();
  if (st.open || st.busy) return;
  const stamp = bugStamp(new Date());
  useBugReport.setState({ busy: true });
  const screenshot = await takeScreenshot();
  useBugReport.setState({ open: true, busy: false, stamp, screenshot });
}

export function closeBugReport() {
  useBugReport.setState({ open: false, screenshot: null });
}

/** Writes the report and shows where it went. */
export async function saveBugReport(note: string) {
  const { stamp, screenshot } = useBugReport.getState();
  useBugReport.setState({ busy: true });
  try {
    const folder = await ipc.captureBug(stamp, note, screenshot);
    log("bug-report", { folder, picture: screenshot !== null });
    const shown = folder.replace(/^.*?(bugs[\\/])/, "$1");
    say(
      i18n.t("bug.saved", { folder: shown }) +
        (screenshot ? "" : ` ${i18n.t("bug.noPicture")}`),
      false,
    );
  } catch (e) {
    say(e instanceof Error ? e.message : String(e), true);
  } finally {
    useBugReport.setState({ busy: false });
    closeBugReport();
  }
}
