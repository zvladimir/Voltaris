// Inspector of a chart widget: title, source, unit and curves.

import { useTranslation } from "react-i18next";
import Field from "../Field";
import Section from "../Section";
import {
  BLOCK_QUANTITIES,
  changeUnit,
  chartUnit,
  hasSeries,
  SYSTEM_QUANTITIES,
  toggleSeries,
  type Unit,
  UNITS,
} from "../charts";
import type { Block, ChartSeriesRef, ChartWidget, Quantity } from "../ipc";
import { useStore } from "../store";

const NO_BLOCKS: Block[] = [];

/** Properties of a chart widget: title, where the data comes from and which curves it shows. */
export function ChartInspector({ chart }: { chart: ChartWidget }) {
  const { t } = useTranslation();
  const blocks = useStore((s) => s.doc?.project.blocks) ?? NO_BLOCKS;
  const data = useStore((
    s,
  ) => (chart.source === "Timeline"
    ? s.timelineData
    : s.transient?.timeline ?? null)
  );
  const { apply } = useStore.getState();
  const save = (next: ChartWidget) =>
    void apply({ SetChart: { id: chart.id, chart: next, pos: null } });
  const unit = chartUnit(chart);
  const full = chart.series.length >= 16;

  // With data at hand only curves that exist are offered; shown ones always stay listed.
  const offered = (block: string | null, q: Quantity) =>
    !data || hasSeries(chart, { block, quantity: q }) ||
    data.series.some((s) => s.block === block && s.quantity === q);

  const row = (ref: ChartSeriesRef) => (
    <label key={`${ref.block}.${ref.quantity}`} className="check-row">
      <input
        type="checkbox"
        checked={hasSeries(chart, ref)}
        disabled={!hasSeries(chart, ref) && full}
        onChange={() =>
          save(toggleSeries(chart, ref))}
      />
      {t(`timeline.q.${ref.quantity}`)}
    </label>
  );

  const systemRows = unit === "W"
    ? SYSTEM_QUANTITIES.filter((q) => offered(null, q))
    : [];
  return (
    <>
      <Section id="chart-main" title={t("chartw.title")}>
        <Field
          label={t("inspector.name")}
          unit=""
          value={chart.title}
          onCommit={(title) => {
            save({ ...chart, title: title.trim() });
            return true;
          }}
        />
        <label className="field">
          <span>{t("chartw.source")}</span>
          <select
            value={chart.source}
            onChange={(e) =>
              save({
                ...chart,
                source: e.target.value as ChartWidget["source"],
              })}
          >
            <option value="Timeline">{t("chartw.sourceTimeline")}</option>
            <option value="Transient">{t("chartw.sourceTransient")}</option>
          </select>
        </label>
        <label className="field">
          <span>{t("chartw.unit")}</span>
          <select
            value={unit}
            onChange={(e) => save(changeUnit(chart, e.target.value as Unit))}
          >
            {UNITS.map((u) => (
              <option key={u} value={u}>
                {t(`chartw.unit_${u}`)}
              </option>
            ))}
          </select>
        </label>
        <p className="hint">{t("chartw.hint")}</p>
      </Section>
      <Section
        id="chart-series"
        title={t("chartw.curves")}
        badge={<span className="count">{chart.series.length}</span>}
      >
        {systemRows.length > 0 && (
          <div className="series-group">
            <b>{t("timeline.systemRow")}</b>
            {systemRows.map((q) => row({ block: null, quantity: q }))}
          </div>
        )}
        {blocks.map((b) => {
          const qs = BLOCK_QUANTITIES[unit].filter((q) => offered(b.id, q));
          return qs.length === 0
            ? null
            : (
              <div key={b.id} className="series-group">
                <b>{b.name}</b>
                {qs.map((q) => row({ block: b.id, quantity: q }))}
              </div>
            );
        })}
        {!data && <p className="hint">{t(`chartw.run.${chart.source}`)}</p>}
      </Section>
      <Section id="chart-actions" title={t("chartw.actions")}>
        <button
          onClick={() =>
            void apply({ SetChart: { id: chart.id, chart: null, pos: null } })}
        >
          {t("chartw.remove")}
        </button>
      </Section>
    </>
  );
}
