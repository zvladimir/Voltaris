import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { exportWithDialog, type Format } from "./exporter";
import type { PageWidget } from "./ipc";
import { useStore } from "./store";

/** One shared empty list: a selector must return the same value while nothing changed. */
const NO_PAGES: PageWidget[] = [];

/** Export of the schematic, or of one page of it, as a picture. */
export default function ExportDialog() {
  const { t } = useTranslation();
  const open = useStore((s) => s.exportOpen);
  const pages = useStore((s) => s.doc?.project.pages ?? NO_PAGES);
  const selected = useStore((s) => s.selected);
  const hasBlocks = useStore((s) => (s.doc?.project.blocks.length ?? 0) > 0);
  const canExport = useStore((s) => s.canvas?.canExport() ?? false);
  const [areaId, setAreaId] = useState("all");
  const [format, setFormat] = useState<Format>("png");
  const [scale, setScale] = useState(4);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ text: string; error: boolean } | null>(null);
  const close = useRef<HTMLButtonElement>(null);

  // A page that is selected is the area to start with.
  useEffect(() => {
    if (!open) return;
    setNote(null);
    setAreaId(pages.some((p) => p.id === selected) ? selected! : "all");
    queueMicrotask(() => close.current?.focus());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
  if (!open) return null;

  const shut = () => useStore.getState().setExportOpen(false);
  const ready = canExport && hasBlocks && !busy;
  const run = async () => {
    setBusy(true);
    setNote(null);
    try {
      const area = areaId === "all"
        ? ({ kind: "all" } as const)
        : ({ kind: "page", id: areaId } as const);
      const path = await exportWithDialog({ area, format, scale });
      if (path) setNote({ text: t("export.saved", { path }), error: false });
    } catch (e) {
      setNote({ text: t("export.failed", { error: String(e) }), error: true });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="overlay" onMouseDown={shut}>
      <div
        className="export-dialog"
        role="dialog"
        aria-label={t("export.title")}
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.key === "Escape" && shut()}
      >
        <h2>{t("export.title")}</h2>
        <fieldset>
          <legend>{t("export.area")}</legend>
          {[{ id: "all", title: t("export.all") }, ...pages].map((p) => (
            <label key={p.id} className="radio-row">
              <input
                type="radio"
                name="export-area"
                checked={areaId === p.id}
                onChange={() => setAreaId(p.id)}
              />
              {"title" in p ? p.title : ""}
            </label>
          ))}
        </fieldset>
        <fieldset>
          <legend>{t("export.format")}</legend>
          {(["png", "svg"] as const).map((f) => (
            <label key={f} className="radio-row">
              <input
                type="radio"
                name="export-format"
                checked={format === f}
                onChange={() => setFormat(f)}
              />
              {t(`export.${f}`)}
              <small>{t(`export.${f}Hint`)}</small>
            </label>
          ))}
        </fieldset>
        <label className="setting">
          {t("export.scale")}
          <select
            value={scale}
            disabled={format === "svg"}
            onChange={(e) => setScale(Number(e.target.value))}
          >
            {[1, 2, 4, 6, 8].map((k) => <option key={k} value={k}>{k} ×</option>)}
          </select>
        </label>
        {!canExport && <p className="hint bad">{t("export.tooBig")}</p>}
        {canExport && !hasBlocks && <p className="hint">{t("export.empty")}</p>}
        {note && (
          <p className={note.error ? "hint bad" : "hint"} role="status">
            {note.text}
          </p>
        )}
        <div className="export-buttons">
          <button ref={close} onClick={shut}>{t("export.close")}</button>
          <button className="primary" disabled={!ready} onClick={() => void run()}>
            {busy ? t("export.working") : t("export.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
