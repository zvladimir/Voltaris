// Inspector of a table widget: title, rows and columns.

import { useTranslation } from "react-i18next";
import Field from "../Field";
import Section from "../Section";
import type { Block, TableWidget } from "../ipc";
import { useStore } from "../store";
import { COLUMNS, hasColumn, toggleBlock, toggleColumn } from "../tables";

const NO_BLOCKS: Block[] = [];

/** Properties of a table widget: title, columns and rows. */
export function TableInspector({ table }: { table: TableWidget }) {
  const { t } = useTranslation();
  const blocks = useStore((s) => s.doc?.project.blocks) ?? NO_BLOCKS;
  const { apply } = useStore.getState();
  const save = (next: TableWidget) =>
    void apply({ SetTable: { id: table.id, table: next, pos: null } });
  return (
    <>
      <Section id="table-main" title={t("tablew.title")}>
        <Field
          label={t("inspector.name")}
          unit=""
          value={table.title}
          onCommit={(title) => {
            save({ ...table, title: title.trim() });
            return true;
          }}
        />
        <p className="hint">{t("tablew.hint")}</p>
      </Section>
      <Section
        id="table-columns"
        title={t("tablew.columns")}
        badge={<span className="count">{table.columns.length}</span>}
      >
        {COLUMNS.map((c) => (
          <label key={c} className="check-row">
            <input
              type="checkbox"
              checked={hasColumn(table, c)}
              onChange={() => save(toggleColumn(table, c))}
            />
            {t(`tablew.col.${c}`)}
          </label>
        ))}
      </Section>
      <Section
        id="table-rows"
        title={t("tablew.rows")}
        badge={<span className="count">{table.blocks.length}</span>}
      >
        <label className="check-row">
          <input
            type="checkbox"
            checked={table.system}
            onChange={(e) => save({ ...table, system: e.target.checked })}
          />
          {t("tablew.systemRow")}
        </label>
        <div className="sweep-actions">
          <button
            onClick={() => save({ ...table, blocks: blocks.map((b) => b.id) })}
          >
            {t("tablew.allBlocks")}
          </button>
          <button onClick={() => save({ ...table, blocks: [] })}>
            {t("tablew.noBlocks")}
          </button>
        </div>
        {blocks.map((b) => (
          <label key={b.id} className="check-row">
            <input
              type="checkbox"
              checked={table.blocks.includes(b.id)}
              onChange={() => save(toggleBlock(table, b.id))}
            />
            {b.name}
          </label>
        ))}
      </Section>
      <Section id="table-actions" title={t("chartw.actions")}>
        <button
          onClick={() =>
            void apply({ SetTable: { id: table.id, table: null, pos: null } })}
        >
          {t("tablew.remove")}
        </button>
      </Section>
    </>
  );
}
