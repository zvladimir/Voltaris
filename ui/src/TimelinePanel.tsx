import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import Chart from "./LazyChart";
import Field from "./Field";
import { unitOf } from "./charts";
import type { Quantity, RunInfo, Timeline } from "./ipc";
import { useStore } from "./store";
import { formatQuantity, formatSI, parseQuantity } from "./units";

type Group = "V" | "I" | "P";
const GROUPS: Record<Group, Quantity[]> = {
  V: ["VIn", "VOut"],
  I: ["IIn", "IOut"],
  P: ["PIn", "POut", "PLoss"],
};

/** Joules as watt-hours when that reads better (a battery is rated in Wh). */
function energy(j: number): string {
  return Math.abs(j) >= 3600 ? formatSI(j / 3600, "Wh") : formatSI(j, "J");
}

export function Curves({ timeline }: { timeline: Timeline }) {
  const { t } = useTranslation();
  const blocks = useStore((s) => s.doc?.project.blocks);
  const [block, setBlock] = useState<string | null>(null);
  const [group, setGroup] = useState<Group>("I");
  const withSeries = useMemo(
    () =>
      (blocks ?? []).filter((b) =>
        timeline.series.some((s) => s.block === b.id)
      ),
    [blocks, timeline],
  );
  const chosen = block ?? withSeries[0]?.id ?? null;

  const system = timeline.series
    .filter((s) => s.block === null)
    .map((s) => ({
      label: t(`timeline.q.${s.quantity}`),
      unit: "W",
      values: s.values,
    }));
  const own = timeline.series
    .filter((s) => s.block === chosen && GROUPS[group].includes(s.quantity))
    .map((s) => ({
      label: t(`timeline.q.${s.quantity}`),
      unit: unitOf(s.quantity),
      values: s.values,
    }));

  return (
    <div className="timeline-charts">
      <div>
        <h4>{t("timeline.system")}</h4>
        <Chart xs={timeline.times} series={system} height={170} />
      </div>
      <div>
        <h4 className="chart-head">
          <select
            value={chosen ?? ""}
            onChange={(e) => setBlock(e.target.value)}
            aria-label={t("timeline.block")}
            title={t("help.timeline.block")}
          >
            {withSeries.map((b) => (
              <option key={b.id} value={b.id}>
                {b.name}
              </option>
            ))}
          </select>
          <select
            value={group}
            onChange={(e) => setGroup(e.target.value as Group)}
            aria-label={t("timeline.quantity")}
            title={t("help.timeline.quantity")}
          >
            <option value="V">{t("timeline.voltage")}</option>
            <option value="I">{t("timeline.current")}</option>
            <option value="P">{t("timeline.power")}</option>
          </select>
        </h4>
        {own.length > 0
          ? <Chart xs={timeline.times} series={own} height={170} />
          : <p className="hint">{t("timeline.noSeries")}</p>}
      </div>
    </div>
  );
}

function Tables({ timeline }: { timeline: Timeline }) {
  const { t } = useTranslation();
  const blocks = useStore((s) => s.doc?.project.blocks);
  const name = (
    id: string | null,
  ) => (id === null
    ? t("timeline.systemRow")
    : (blocks?.find((b) => b.id === id)?.name ?? id.slice(0, 8)));
  const e = (block: string | null, q: Quantity) =>
    timeline.energy.find((x) => x.block === block && x.quantity === q)?.joules;
  const rows: (string | null)[] = [
    null,
    ...new Set(timeline.energy.filter((x) => x.block).map((x) => x.block)),
  ];
  return (
    <div className="timeline-tables">
      <table>
        <thead>
          <tr>
            <th title={t("help.timeline.energy")}>{t("timeline.energy")}</th>
            <th title={t("help.timeline.taken")}>{t("timeline.taken")}</th>
            <th title={t("help.timeline.wasted")}>{t("timeline.wasted")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((b) => (
            <tr key={b ?? "system"}>
              <td>{name(b)}</td>
              <td>
                {b === null
                  ? `${energy(e(null, "PSources") ?? 0)} → ${
                    energy(e(null, "PLoads") ?? 0)
                  }`
                  : energy(e(b, "PIn") ?? 0)}
              </td>
              <td>{energy(e(b, "PLoss") ?? 0)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <table>
        <thead>
          <tr>
            <th title={t("help.timeline.peaks")}>{t("timeline.peaks")}</th>
            <th title={t("help.timeline.value")}>{t("timeline.value")}</th>
            <th title={t("help.timeline.at")}>{t("timeline.at")}</th>
          </tr>
        </thead>
        <tbody>
          {timeline.peaks.map((p, i) => (
            <tr key={i}>
              <td>
                {name(p.block)} · {t(`timeline.q.${p.quantity}`)}
              </td>
              <td>
                {formatSI(p.value, unitOf(p.quantity))}
              </td>
              <td>{formatSI(p.t, "s")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function RunRow({ run, selected }: { run: RunInfo; selected: boolean }) {
  const { t } = useTranslation();
  const finished = run.done + run.failed + run.timeout + run.cancelled;
  const { selectTimeline, cancelRun, deleteRun } = useStore.getState();
  return (
    <li className={selected ? "selected" : ""}>
      <button className="link" onClick={() => void selectTimeline(run.id)}>
        {new Date((run.created ?? 0) * 1000).toLocaleTimeString()}
      </button>
      <span className="run-counts">
        {finished}/{run.total}
        {run.failed + run.timeout > 0 && (
          <b className="bad">
            {t("sweep.n_failed", { count: run.failed + run.timeout })}
          </b>
        )}
      </span>
      {run.queued + run.running > 0 && (
        <button
          title={t("help.sweep.cancel")}
          onClick={() => void cancelRun(run.id)}
        >
          {t("sweep.cancel")}
        </button>
      )}
      <button
        onClick={() => void deleteRun(run.id)}
        aria-label={t("sweep.delete")}
        title={t("help.sweep.delete")}
      >
        ×
      </button>
    </li>
  );
}

/** Quasi-static timeline: the whole scheme calculated at every instant of the load profiles. */
export default function TimelinePanel() {
  const { t } = useTranslation();
  const doc = useStore((s) => s.doc);
  const timeline = useStore((s) => s.timelineData);
  const selected = useStore((s) => s.selectedTimeline);
  const { startTimeline } = useStore.getState();
  const [horizon, setHorizon] = useState<string>("");
  if (!doc) return null;

  const suggested = doc.suggested_horizon;
  const runs = doc.runs.filter((r) => r.timeline);
  const parsed = horizon.trim() === ""
    ? (suggested ?? null)
    : parseQuantity(horizon, "s");
  const valid = parsed !== null && parsed > 0;

  return (
    <section className="tab-panel timeline-panel">
      <div className="timeline-side">
        <h3>{t("timeline.title")}</h3>
        {suggested === null && (
          <p className="hint">{t("timeline.noProfiles")}</p>
        )}
        <Field
          label={t("timeline.horizon")}
          help={t("help.timeline.horizon")}
          unit="s"
          placeholder={suggested !== null ? formatQuantity(suggested) : ""}
          value={horizon}
          onCommit={(text) => {
            setHorizon(text);
            return text.trim() === "" || parseQuantity(text, "s") !== null;
          }}
        />
        <button
          title={t("help.timeline.run")}
          disabled={!valid || suggested === null}
          onClick={() => void startTimeline(parsed)}
        >
          {t("timeline.run")}
        </button>
        <ul className="timeline-runs">
          {runs.map((r) => (
            <RunRow key={r.id} run={r} selected={r.id === selected} />
          ))}
        </ul>
      </div>
      <div className="timeline-main">
        {timeline && timeline.times.length > 0
          ? (
            <>
              {timeline.missing > 0 && (
                <p className="field-error">
                  {t("timeline.missing", { count: timeline.missing })}
                </p>
              )}
              <Curves timeline={timeline} />
              <Tables timeline={timeline} />
            </>
          )
          : (
            <p className="hint">
              {runs.length > 0 ? t("timeline.pick") : t("timeline.empty")}
            </p>
          )}
      </div>
    </section>
  );
}
