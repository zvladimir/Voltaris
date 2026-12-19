// Inspector of a page frame: its title and size, and what to do with it.

import { useTranslation } from "react-i18next";
import Field from "../Field";
import Section from "../Section";
import type { PageWidget } from "../ipc";
import { useStore } from "../store";
import { formatQuantity, parseQuantity } from "../units";

export function PageInspector({ page }: { page: PageWidget }) {
  const { t } = useTranslation();
  const { apply } = useStore.getState();
  const save = (next: PageWidget) =>
    void apply({ SetPage: { id: page.id, page: next, pos: null } });
  const size = (key: "width" | "height") => (
    <Field
      key={`${page.id}.${key}`}
      label={t(`pagew.${key}`)}
      unit=""
      value={formatQuantity(page[key])}
      onCommit={(text) => {
        const n = parseQuantity(text, "");
        if (n === null || n < 80 || n > 20000) return false;
        save({ ...page, [key]: Math.round(n) });
        return true;
      }}
    />
  );
  return (
    <Section id="page" title={t("pagew.title")}>
      <Field
        key={`${page.id}.title`}
        label={t("pagew.titleLabel")}
        unit=""
        value={page.title}
        onCommit={(text) => {
          const title = text.trim();
          if (title === "" || title.length > 100) return false;
          save({ ...page, title });
          return true;
        }}
      />
      {size("width")}
      {size("height")}
      <p className="hint">{t("pagew.hint")}</p>
      <button
        onClick={() =>
          void apply({ SetPage: { id: page.id, page: null, pos: null } })}
      >
        {t("pagew.delete")}
      </button>
    </Section>
  );
}
