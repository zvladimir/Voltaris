import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type {
  CaseResult,
  CaseState,
  Project,
  RunInfo,
  Sweep,
  SweepAxis,
} from "./ipc";
import { paramUnit } from "./params";
import { caseProblem } from "./problems";
import {
  axisCount,
  defaultDraft,
  type Draft,
  MAX_CASES,
  toAxis,
  unitOf,
  VARIABLES,
} from "./sweeps";
import { useStore } from "./store";
import {
  formatPercent,
  formatSI,
} from "./units";

function AxisRow({
  draft,
  project,
  onChange,
  onRemove,
}: {
  draft: Draft;
  project: Project;
  onChange: (d: Draft) => void;
  onRemove: () => void;
}) {
  const { t } = useTranslation();
  const isVariable = draft.block === VARIABLES;
  const block = project.blocks.find((b) => b.id === draft.block);
  const keys = isVariable
    ? project.variables.map((v) => v.name)
    : Object.keys(block?.params ?? {});
  const valid = toAxis(draft, project) !== null;
  const unit = unitOf(draft, project);
  const num = (field: "start" | "stop" | "step") => (
    <input
      value={draft[field]}
      aria-invalid={!valid}
      aria-label={t(`sweep.${field}`)}
      title={t(`help.sweep.${field}`)}
      placeholder={t(`sweep.${field}`)}
      onChange={(e) => onChange({ ...draft, [field]: e.target.value })}
    />
  );
  return (
    <div className="axis-row">
      <select
        value={draft.block}
        onChange={(e) => {
          const next = project.blocks.find((b) => b.id === e.target.value);
          const key = e.target.value === VARIABLES
            ? (project.variables[0]?.name ?? "")
            : (Object.keys(next?.params ?? {})[0] ?? "");
          onChange({ ...draft, block: e.target.value, key });
        }}
      >
        {project.blocks
          .filter((b) => Object.keys(b.params).length > 0)
          .map((b) => (
            <option key={b.id} value={b.id}>
              {b.name}
            </option>
          ))}
      </select>
      <select
        value={draft.key}
        onChange={(e) => onChange({ ...draft, key: e.target.value })}
      >
        {keys.map((k) => (
          <option key={k} value={k}>
            {isVariable ? k : t(`param.${k}`, { defaultValue: k })}
          </option>
        ))}
      </select>
      {num("start")}
      {num("stop")}
      {num("step")}
      <em>{unit}</em>
      <button
        onClick={onRemove}
        aria-label={t("sweep.removeAxis")}
        title={t("help.sweep.removeAxis")}
      >
        ×
      </button>
    </div>
  );
}

function StateBadge({ state }: { state: CaseState }) {
  const { t } = useTranslation();
  return (
    <span className={`case-state ${state}`}>{t(`sweep.state.${state}`)}</span>
  );
}

function RunSummary({ run }: { run: RunInfo }) {
  const { t } = useTranslation();
  const finished = run.done + run.failed + run.timeout + run.cancelled;
  return (
    <span className="run-counts">
      {finished}/{run.total}
      {run.failed > 0 && (
        <b className="bad">{t("sweep.n_failed", { count: run.failed })}</b>
      )}
      {run.timeout > 0 && (
        <b className="bad">{t("sweep.n_timeout", { count: run.timeout })}</b>
      )}
      {run.cancelled > 0 && (
        <b>{t("sweep.n_cancelled", { count: run.cancelled })}</b>
      )}
    </span>
  );
}

function CaseRow({ c, axes }: { c: CaseResult; axes: SweepAxis[] }) {
  const { t } = useTranslation();
  const s = c.result?.summary;
  const problem = caseProblem(t, c);
  return (
    <tr className={c.state}>
      {c.values.map((v, i) => (
        <td key={i}>{formatSI(v, paramUnit(axes[i]?.key))}</td>
      ))}
      <td>
        <StateBadge state={c.state} />
      </td>
      <td>{c.attempts}</td>
      <td>{s && c.state === "Done" ? formatSI(s.p_loads, "W") : ""}</td>
      <td>{s && c.state === "Done" ? formatSI(s.p_loss, "W") : ""}</td>
      <td>{s && c.state === "Done" ? formatPercent(s.eta) : ""}</td>
      <td className="case-error">{problem?.text ?? ""}</td>
    </tr>
  );
}

export default function SweepPanel() {
  const { t } = useTranslation();
  const doc = useStore((s) => s.doc);
  const runDetail = useStore((s) => s.runDetail);
  const selectedRun = useStore((s) => s.selectedRun);
  const { startSweep, cancelRun, deleteRun, selectRun } = useStore.getState();
  const [axes, setAxes] = useState<Draft[]>([]);

  const project = doc?.project;
  const parsed = useMemo(
    () => axes.map((d) => (project ? toAxis(d, project) : null)),
    [axes, project],
  );
  const valid = parsed.length > 0 && parsed.every((a) => a !== null);
  const total = valid ? parsed.reduce((n, a) => n * axisCount(a!), 1) : 0;
  const tooMany = total > MAX_CASES;

  if (!doc || !project) return null;

  function addAxis() {
    const d = project ? defaultDraft(project) : null;
    if (d) setAxes([...axes, d]);
  }

  function run() {
    const sweep: Sweep = {
      axes: parsed.filter((a): a is SweepAxis => a !== null),
    };
    void startSweep(sweep);
  }

  const nameOf = (id: string) =>
    project.blocks.find((b) => b.id === id)?.name ?? id.slice(0, 8);
  const active = (r: RunInfo) => r.queued + r.running > 0;

  return (
    <section className="tab-panel sweep-panel">
      <div className="sweep-form">
        <h3>{t("sweep.title")}</h3>
        {axes.length === 0 && <p className="hint">{t("sweep.empty")}</p>}
        {axes.map((d, i) => (
          <AxisRow
            key={i}
            draft={d}
            project={project}
            onChange={(next) =>
              setAxes(axes.map((o, j) => (j === i ? next : o)))}
            onRemove={() => setAxes(axes.filter((_, j) => j !== i))}
          />
        ))}
        <div className="sweep-actions">
          <button
            title={t("help.sweep.addAxis")}
            onClick={addAxis}
            disabled={axes.length >= 3 || !defaultDraft(project)}
          >
            {t("sweep.addAxis")}
          </button>
          <button
            title={t("help.sweep.run")}
            onClick={run}
            disabled={!valid || tooMany}
          >
            {t("sweep.run", { count: valid ? total : 0 })}
          </button>
        </div>
        {tooMany && (
          <p className="hint bad">{t("sweep.tooMany", { max: MAX_CASES })}</p>
        )}
      </div>

      <div className="sweep-runs">
        <h3>{t("sweep.runs")}</h3>
        {doc.runs.filter((r) => !r.timeline).length === 0 && (
          <p className="hint">{t("sweep.noRuns")}</p>
        )}
        <ul>
          {doc.runs.filter((r) => !r.timeline).map((r) => (
            <li key={r.id} className={r.id === selectedRun ? "selected" : ""}>
              <button
                className="link"
                onClick={() =>
                  void selectRun(r.id)}
              >
                {new Date((r.created ?? 0) * 1000).toLocaleTimeString()}
              </button>{" "}
              <RunSummary run={r} />
              {r.stale && (
                <span className="stale-tag" title={t("sweep.staleHint")}>
                  {t("sweep.stale")}
                </span>
              )}
              {active(r) && (
                <button
                  title={t("help.sweep.cancel")}
                  onClick={() => void cancelRun(r.id)}
                >
                  {t("sweep.cancel")}
                </button>
              )}
              <button
                onClick={() =>
                  void deleteRun(r.id)}
                aria-label={t("sweep.delete")}
                title={t("help.sweep.delete")}
              >
                ×
              </button>
            </li>
          ))}
        </ul>
      </div>

      <div className="sweep-table">
        {runDetail
          ? (
            <table>
              <thead>
                <tr>
                  {runDetail.sweep.axes.map((a, i) => (
                    <th key={i}>
                      {nameOf(a.block)} ·{" "}
                      {t(`param.${a.key}`, { defaultValue: a.key })}
                    </th>
                  ))}
                  <th title={t("help.sweep.col.state")}>
                    {t("sweep.col.state")}
                  </th>
                  <th title={t("help.sweep.col.attempts")}>
                    {t("sweep.col.attempts")}
                  </th>
                  <th title={t("help.sweep.col.loads")}>
                    {t("sweep.col.loads")}
                  </th>
                  <th title={t("help.sweep.col.loss")}>
                    {t("sweep.col.loss")}
                  </th>
                  <th>η</th>
                  <th title={t("help.sweep.col.error")}>
                    {t("sweep.col.error")}
                  </th>
                </tr>
              </thead>
              <tbody>
                {runDetail.cases.map((c, i) => (
                  <CaseRow key={i} c={c} axes={runDetail.sweep.axes} />
                ))}
              </tbody>
            </table>
          )
          : <p className="hint">{t("sweep.pick")}</p>}
      </div>
    </section>
  );
}
