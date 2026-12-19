import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Project, Scenario } from "./ipc";
import { paramUnit } from "./params";
import {
  canShort,
  type Choice,
  rangedParams,
  setPick,
  setProfileRule,
  setSwitch,
  standardScenarios,
} from "./scenarios";
import { useStore } from "./store";
import { formatPercent, formatSI } from "./units";

/** Stable empty list: a selector must not return a new array on every call. */
const NONE: Scenario[] = [];

function PicksTable(
  { scenario, project }: { scenario: Scenario; project: Project },
) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const rows = rangedParams(project);
  if (rows.length === 0) {
    return <p className="hint">{t("scenario.noRanges")}</p>;
  }

  const choose = (block: string, key: string, choice: Choice) =>
    void apply(setPick(scenario, block, key, choice));

  return (
    <table>
      <thead>
        <tr>
          <th title={t("help.scenario.parameter")}>
            {t("scenario.parameter")}
          </th>
          <th title={t("help.scenario.range")}>{t("scenario.range")}</th>
          <th title={t("help.scenario.value")}>{t("scenario.value")}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(({ block, key }) => {
          const range = block.ranges?.[key];
          const current: Choice = scenario.picks.find((p) =>
            p.block === block.id && p.key === key
          )?.pick ?? "Nom";
          const unit = paramUnit(key);
          return (
            <tr key={`${block.id}.${key}`}>
              <td>
                {block.name} · {t(`param.${key}`, { defaultValue: key })}
              </td>
              <td>
                {formatSI(range?.min, unit)} … {formatSI(range?.max, unit)}
              </td>
              <td>
                <select
                  value={current}
                  onChange={(e) =>
                    choose(block.id, key, e.target.value as Choice)}
                >
                  <option value="Min">{t("scenario.min")}</option>
                  <option value="Nom">{t("scenario.nom")}</option>
                  <option value="Max">{t("scenario.max")}</option>
                </select>
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** Which profile each load follows in this scenario: its own, none, or another profile. */
function ProfileRows(
  { scenario, project }: { scenario: Scenario; project: Project },
) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const loads = project.blocks.filter((b) => b.kind === "Load");
  if (loads.length === 0 || project.profiles.length === 0) return null;

  const choose = (block: string, value: string) =>
    void apply(setProfileRule(scenario, block, value));

  return (
    <table>
      <thead>
        <tr>
          <th title={t("help.scenario.load")}>{t("scenario.load")}</th>
          <th title={t("help.scenario.profile")}>{t("scenario.profile")}</th>
        </tr>
      </thead>
      <tbody>
        {loads.map((b) => {
          const own = scenario.profiles.find((p) => p.block === b.id);
          const value = own ? (own.profile ?? "none") : "inherit";
          return (
            <tr key={b.id}>
              <td>{b.name}</td>
              <td>
                <select
                  value={value}
                  onChange={(e) => choose(b.id, e.target.value)}
                >
                  <option value="inherit">{t("scenario.inherit")}</option>
                  <option value="none">{t("profile.none")}</option>
                  {project.profiles.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name || t("profile.untitled")}
                    </option>
                  ))}
                </select>
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** Which blocks this scenario switches on or off (the others stay as in the scheme). */
function SwitchRows(
  { scenario, project }: { scenario: Scenario; project: Project },
) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const blocks = project.blocks.filter((b) => b.kind !== "Junction");
  if (blocks.length === 0) return null;

  const choose = (block: string, value: string) =>
    void apply(setSwitch(scenario, block, value));

  return (
    <>
      <table>
        <thead>
          <tr>
            <th title={t("help.scenario.switch")}>{t("scenario.switches")}</th>
            <th />
          </tr>
        </thead>
      <tbody>
        {blocks.map((b) => {
          const own = (scenario.switches ?? []).find((s) => s.block === b.id);
          const value = own
            ? (own.short ? "short" : own.on ? "on" : "off")
            : "scheme";
          return (
            <tr key={b.id}>
              <td>{b.name}</td>
              <td>
                <select
                  value={value}
                  onChange={(e) => choose(b.id, e.target.value)}
                >
                  <option value="scheme">{t("scenario.asScheme")}</option>
                  <option value="on">{t("scenario.switchOn")}</option>
                  <option value="off">{t("scenario.switchOff")}</option>
                  {canShort(b.kind) && (
                    <option value="short">{t("scenario.shortCircuit")}</option>
                  )}
                </select>
              </td>
            </tr>
          );
        })}
        </tbody>
      </table>
      {blocks.some((b) => canShort(b.kind)) && (
        <p className="hint">{t("scenario.shortHint")}</p>
      )}
    </>
  );
}

function Comparison() {
  const { t } = useTranslation();
  const rows = useStore((s) => s.comparison);
  const comparing = useStore((s) => s.comparing);
  const scenarios = useStore((s) => s.doc?.project.scenarios) ?? NONE;
  const compare = useStore.getState().compareScenarios;

  return (
    <div className="comparison">
      <button
        title={t("help.scenario.compare")}
        onClick={() => void compare()}
        disabled={comparing || scenarios.length === 0}
      >
        {comparing ? t("calc.running") : t("scenario.compare")}
      </button>
      {rows && (
        <table>
          <thead>
            <tr>
              <th>{t("scenario.title")}</th>
              <th>{t("calc.loads")}</th>
              <th>{t("calc.loss")}</th>
              <th>η</th>
              <th title={t("help.scenario.errors")}>{t("scenario.errors")}</th>
              <th title={t("help.scenario.warnings")}>
                {t("scenario.warnings")}
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => {
              const name = r.scenario
                ? (scenarios.find((s) => s.id === r.scenario)?.name ?? "?")
                : t("scenario.nominal");
              const errors = r.findings.filter((f) =>
                f.severity === "Error"
              ).length +
                r.result.diagnostics.filter((d) => d.severity === "Error")
                  .length;
              const warnings = r.findings.filter((f) =>
                f.severity === "Warning"
              ).length +
                r.result.diagnostics.filter((d) => d.severity === "Warning")
                  .length;
              const ok = r.result.blocks &&
                Object.keys(r.result.blocks).length > 0;
              return (
                <tr key={r.scenario ?? "nominal"}>
                  <td>{name}</td>
                  <td>{ok ? formatSI(r.result.summary.p_loads, "W") : "—"}</td>
                  <td>{ok ? formatSI(r.result.summary.p_loss, "W") : "—"}</td>
                  <td>{ok ? formatPercent(r.result.summary.eta) : "—"}</td>
                  <td className={errors > 0 ? "bad" : ""}>{errors}</td>
                  <td className={warnings > 0 ? "warn" : ""}>{warnings}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </div>
  );
}

export default function ScenarioPanel() {
  const { t } = useTranslation();
  const doc = useStore((s) => s.doc);
  const { apply, setActiveScenario } = useStore.getState();
  const [selected, setSelected] = useState<string | null>(null);
  if (!doc) return null;

  const { project } = doc;
  const current = project.scenarios.find((s) => s.id === selected) ??
    project.scenarios[0] ?? null;

  function add() {
    const id = crypto.randomUUID();
    const name = `${t("scenario.new")} ${project.scenarios.length + 1}`;
    void apply({
      SetScenario: { id, scenario: { id, name, picks: [], profiles: [], switches: [] } },
    });
    setSelected(id);
  }

  function addStandard() {
    const names = {
      lowInput: t("scenario.std.lowInput"),
      highInput: t("scenario.std.highInput"),
      maxLoad: t("scenario.std.maxLoad"),
      worst: t("scenario.std.worst"),
    };
    const made = standardScenarios(project, names);
    if (made.length === 0) return;
    void apply({
      Batch: {
        ops: made.map((s) => ({ SetScenario: { id: s.id, scenario: s } })),
      },
    });
    setSelected(made[0].id);
  }

  return (
    <section className="tab-panel scenario-panel">
      <div className="scenario-list">
        <h3>{t("scenario.title")}</h3>
        <label className="scenario-active">
          <input
            type="radio"
            name="scenario"
            checked={doc.active_scenario === null}
            onChange={() => void setActiveScenario(null)}
          />
          {t("scenario.nominal")}
        </label>
        {project.scenarios.map((s) => (
          <div
            key={s.id}
            className={s.id === current?.id
              ? "scenario-row selected"
              : "scenario-row"}
          >
            <input
              type="radio"
              name="scenario"
              aria-label={t("scenario.use")}
              title={t("help.scenario.use")}
              checked={doc.active_scenario === s.id}
              onChange={() => void setActiveScenario(s.id)}
            />
            <input
              className="scenario-name"
              defaultValue={s.name}
              key={s.name}
              onFocus={() => setSelected(s.id)}
              onBlur={(e) => {
                const name = e.target.value.trim();
                if (name !== "" && name !== s.name) {
                  void apply({
                    SetScenario: { id: s.id, scenario: { ...s, name } },
                  });
                }
              }}
              onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            />
            <button
              className="mini"
              aria-label={t("scenario.remove")}
              title={t("help.scenario.remove")}
              onClick={() =>
                void apply({ SetScenario: { id: s.id, scenario: null } })}
            >
              ×
            </button>
          </div>
        ))}
        <div className="sweep-actions">
          <button title={t("help.scenario.add")} onClick={add}>
            {t("scenario.add")}
          </button>
          <button onClick={addStandard} title={t("scenario.standardHint")}>
            {t("scenario.standard")}
          </button>
        </div>
      </div>
      <div className="scenario-picks">
        <h3>{current ? current.name : t("scenario.picks")}</h3>
        {current
          ? (
            <>
              <PicksTable scenario={current} project={project} />
              <ProfileRows scenario={current} project={project} />
              <SwitchRows scenario={current} project={project} />
            </>
          )
          : <p className="hint">{t("scenario.empty")}</p>}
      </div>
      <Comparison />
    </section>
  );
}
