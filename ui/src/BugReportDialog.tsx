import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { closeBugReport, saveBugReport, useBugReport } from "./bugReport";

/** The one-line question of "Capture bug", and the line at the bottom that says where it went. */
export default function BugReport() {
  const { t } = useTranslation();
  const open = useBugReport((s) => s.open);
  const busy = useBugReport((s) => s.busy);
  const notice = useBugReport((s) => s.notice);
  const isError = useBugReport((s) => s.noticeIsError);
  const [note, setNote] = useState("");
  const field = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setNote("");
      queueMicrotask(() => field.current?.focus());
    }
  }, [open]);

  return (
    <>
      {open && (
        <div className="overlay" onMouseDown={closeBugReport}>
          <form
            className="bug-dialog"
            role="dialog"
            aria-label={t("bug.title")}
            onMouseDown={(e) => e.stopPropagation()}
            onKeyDown={(e) => e.key === "Escape" && closeBugReport()}
            onSubmit={(e) => {
              e.preventDefault();
              void saveBugReport(note);
            }}
          >
            <h2>{t("bug.title")}</h2>
            <input
              ref={field}
              value={note}
              placeholder={t("bug.note")}
              aria-label={t("bug.note")}
              onChange={(e) => setNote(e.target.value)}
            />
            <div className="bug-buttons">
              <button type="button" onClick={closeBugReport}>
                {t("bug.cancel")}
              </button>
              <button type="submit" disabled={busy}>{t("bug.save")}</button>
            </div>
          </form>
        </div>
      )}
      {notice && (
        <div
          className={isError ? "bug-notice error" : "bug-notice"}
          role={isError ? "alert" : "status"}
        >
          {notice}
        </div>
      )}
    </>
  );
}
