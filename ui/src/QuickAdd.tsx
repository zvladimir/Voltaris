import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { entryName, searchLibrary } from "./catalog";
import { useStore } from "./store";

/** Ctrl+K: type a few letters of a component, Enter adds it next to the selected block. */
export default function QuickAdd() {
  const { t, i18n } = useTranslation();
  const open = useStore((s) => s.quickAddOpen);
  const library = useStore((s) => s.library);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActive(0);
      // after the dialog is in the DOM
      queueMicrotask(() => input.current?.focus());
    }
  }, [open]);

  const results = useMemo(
    () => searchLibrary(library, query, i18n.language).slice(0, 12),
    [library, query, i18n.language],
  );
  if (!open) return null;

  const close = () => useStore.getState().setQuickAdd(false);
  const choose = (i: number) => {
    const e = results[i];
    if (!e) return;
    close();
    void useStore.getState().addSmart(e.component.id, e.component.version);
  };

  return (
    <div className="overlay" onMouseDown={close}>
      <div
        className="quick-add"
        role="dialog"
        aria-label={t("quickAdd.title")}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <input
          ref={input}
          value={query}
          placeholder={t("quickAdd.placeholder")}
          onChange={(e) => {
            setQuery(e.target.value);
            setActive(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape") close();
            else if (e.key === "ArrowDown") {
              e.preventDefault();
              setActive((a) => Math.min(a + 1, results.length - 1));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setActive((a) => Math.max(a - 1, 0));
            } else if (e.key === "Enter") choose(active);
          }}
        />
        <ul role="listbox">
          {results.map((e, i) => (
            <li
              key={`${e.component.id}@${e.component.version}`}
              role="option"
              aria-selected={i === active}
              className={i === active ? "active" : ""}
              onMouseEnter={() => setActive(i)}
              onClick={() => choose(i)}
            >
              <span className={`swatch kind-${e.component.kind}`} />
              {entryName(e, i18n.language)}
              <small>
                {t(
                  `library.category.${
                    e.origin === "Project" ? "Project" : e.component.category
                  }`,
                  {
                    defaultValue: e.component.category,
                  },
                )}
              </small>
            </li>
          ))}
          {results.length === 0 && <li className="none">{t("library.none")}
          </li>}
        </ul>
      </div>
    </div>
  );
}
