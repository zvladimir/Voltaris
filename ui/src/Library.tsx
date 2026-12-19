import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { entryName, searchLibrary } from "./catalog";
import { COMPONENT_MIME } from "./dnd";
import Icon from "./Icons";
import type { LibraryEntry } from "./ipc";
import { COMPONENT_CATEGORIES } from "./params";
import { useStore } from "./store";

/**
 * Component palette. Click adds next to the selected block (wired to it), drag drops where
 * you let go, Enter in the search box adds the first match. Ctrl+K opens the same search
 * anywhere. A tab of the left panel (see LeftPanel.tsx).
 */
export default function Library() {
  const { t, i18n } = useTranslation();
  const library = useStore((s) => s.library);
  const [query, setQuery] = useState("");
  const [closed, setClosed] = useState<Record<string, boolean>>({});
  const input = useRef<HTMLInputElement>(null);

  const groups = useMemo(() => {
    const map = new Map<string, LibraryEntry[]>();
    for (const e of searchLibrary(library, query, i18n.language)) {
      const category = e.origin === "Project"
        ? "Project"
        : e.component.category;
      map.set(category, [...(map.get(category) ?? []), e]);
    }
    const rank = (c: string) => {
      const i = COMPONENT_CATEGORIES.indexOf(c);
      return i === -1 ? COMPONENT_CATEGORIES.length : i;
    };
    return [...map.entries()].sort((a, b) =>
      rank(a[0]) - rank(b[0]) || a[0].localeCompare(b[0])
    );
  }, [library, query, i18n.language]);

  const add = (e: LibraryEntry) =>
    void useStore.getState().addSmart(e.component.id, e.component.version);

  return (
    <aside className="library">
      <div className="panel-head">
        <input
          ref={input}
          className="search"
          type="search"
          placeholder={t("library.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              const first = searchLibrary(library, query, i18n.language)[0];
              if (first) add(first);
            }
          }}
        />
      </div>
      <div className="library-list">
        {groups.length === 0 && <p className="hint">{t("library.none")}</p>}
        {groups.map(([category, entries]) => (
          <section key={category}>
            <h3>
              <button
                className="plain"
                aria-expanded={!closed[category]}
                onClick={() =>
                  setClosed({ ...closed, [category]: !closed[category] })}
              >
                <span className={closed[category] ? "chev" : "chev open"}>
                  <Icon name="chevron" />
                </span>
                {t(`library.category.${category}`, { defaultValue: category })}
                <span className="count">{entries.length}</span>
              </button>
            </h3>
            {!closed[category] && (
              <ul>
                {entries.map((e) => (
                  <li key={`${e.component.id}@${e.component.version}`}>
                    <button
                      className={`component kind-${e.component.kind}`}
                      title={(e.component.note?.[i18n.language] ??
                        e.component.note?.en) ??
                        entryName(e, i18n.language)}
                      draggable
                      onDragStart={(ev) => {
                        ev.dataTransfer.setData(
                          COMPONENT_MIME,
                          JSON.stringify({
                            id: e.component.id,
                            version: e.component.version,
                          }),
                        );
                        ev.dataTransfer.effectAllowed = "copy";
                      }}
                      onClick={() =>
                        add(e)}
                    >
                      {entryName(e, i18n.language)}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>
        ))}
      </div>
    </aside>
  );
}
