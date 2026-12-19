// Export of the schematic (or one page of it) as a PNG or SVG file.

import { save } from "@tauri-apps/plugin-dialog";
import i18n from "./i18n";
import * as ipc from "./ipc";
import { log } from "./diag";
import type { Area } from "./exportArea";
import { useStore } from "./store";

export type Format = "png" | "svg";
export type ExportOptions = { area: Area; format: Format; scale: number };

/** Draws the picture (base64 of the file) without writing it. */
export async function renderExport(o: ExportOptions): Promise<string> {
  const canvas = useStore.getState().canvas;
  if (!canvas) throw new Error(i18n.t("export.noCanvas"));
  return await canvas.renderImage(o);
}

/** A file name for the picture: the project and, for a page, its title. */
export function exportFileName(o: ExportOptions): string {
  const { doc } = useStore.getState();
  const project = (doc?.project.name ?? "voltaris").replace(/[\\/:*?"<>|]+/g, "-");
  const page = o.area.kind === "page"
    ? doc?.project.pages.find((p) => p.id === (o.area as { id: string }).id)?.title
    : null;
  const tail = page ? ` - ${page.replace(/[\\/:*?"<>|]+/g, "-")}` : "";
  return `${project}${tail}.${o.format}`;
}

/** Asks where to save, then draws and writes. Returns the path, or `null` if cancelled. */
export async function exportWithDialog(o: ExportOptions): Promise<string | null> {
  const path = await save({
    title: i18n.t("export.saveTitle"),
    defaultPath: exportFileName(o),
    filters: [{ name: o.format.toUpperCase(), extensions: [o.format] }],
  });
  if (!path) return null;
  await exportTo(path, o);
  return path;
}

/** Draws the picture and writes it to `path` (used by the dialog and by tests of the window). */
export async function exportTo(path: string, o: ExportOptions): Promise<void> {
  const data = await renderExport(o);
  await ipc.writeExport(path, data);
  log("export", { path, format: o.format, area: o.area.kind, scale: o.scale });
}
