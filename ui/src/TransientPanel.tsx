import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Curves } from "./TimelinePanel";
import Field from "./Field";
import type { CurrentMetric, TranConfig, VoltageMetric } from "./ipc";
import { problems } from "./problems";
import { useStore } from "./store";
import { formatQuantity, formatSI, parseQuantity } from "./units";

function blockName(
  blocks: { id: string; name: string }[] | undefined,
  id: string,
): string {
  return blocks?.find((b) => b.id === id)?.name ?? id.slice(0, 8);
}

function Metrics(
  { voltages, currents }: {
    voltages: VoltageMetric[];
    currents: CurrentMetric[];
  },
) {
  const { t } = useTranslation();
  const blocks = useStore((s) => s.doc?.project.blocks);
  const label = (id: string, q: string) =>
    `${blockName(blocks, id)} · ${t(`timeline.q.${q}`)}`;
  return (
    <div className="timeline-tables">
      <table>
        <thead>
          <tr>
            <th>{t("transient.voltages")}</th>
            <th title={t("help.transient.start")}>{t("transient.start")}</th>
            <th title={t("help.transient.end")}>{t("transient.end")}</th>
            <th title={t("help.transient.min")}>{t("transient.min")}</th>
            <th title={t("help.transient.drop")}>{t("transient.drop")}</th>
            <th title={t("help.transient.overshoot")}>
              {t("transient.overshoot")}
            </th>
            <th title={t("help.transient.settle")}>{t("transient.settle")}</th>
          </tr>
        </thead>
        <tbody>
          {voltages.map((m) => (
            <tr key={`${m.block}.${m.quantity}`}>
              <td>{label(m.block, m.quantity)}</td>
              <td>{formatSI(m.start, "V")}</td>
              <td>{formatSI(m.end, "V")}</td>
              <td>
                {formatSI(m.min, "V")}{" "}
                <small className="hint">@ {formatSI(m.t_min, "s")}</small>
              </td>
              <td
                className={(m.drop ?? 0) > 0.05 * Math.abs(m.start ?? 1)
                  ? "warn"
                  : ""}
              >
                {formatSI(m.drop, "V")}
              </td>
              <td>{formatSI(m.overshoot, "V")}</td>
              <td>
                {m.settle === null
                  ? t("transient.notSettled")
                  : formatSI(m.settle, "s")}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <table>
        <thead>
          <tr>
            <th>{t("transient.currents")}</th>
            <th title={t("help.transient.peak")}>{t("transient.peak")}</th>
            <th title={t("help.transient.at")}>{t("transient.at")}</th>
            <th title={t("help.transient.end")}>{t("transient.end")}</th>
            <th title={t("help.transient.ratio")}>{t("transient.ratio")}</th>
          </tr>
        </thead>
        <tbody>
          {currents.map((m) => (
            <tr key={`${m.block}.${m.quantity}`}>
              <td>{label(m.block, m.quantity)}</td>
              <td>{formatSI(m.peak, "A")}</td>
              <td>{formatSI(m.t_peak, "s")}</td>
              <td>{formatSI(m.end, "A")}</td>
              <td className={(m.ratio ?? 0) >= 2 ? "warn" : ""}>
                {m.ratio === null ? "—" : `×${m.ratio.toFixed(1)}`}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Transient simulation (.tran): capacitors, inductors, start-up and load steps over time. */
export default function TransientPanel() {
  const { t } = useTranslation();
  const suggested = useStore((s) => s.doc?.suggested_horizon ?? null);
  const output = useStore((s) => s.transient);
  const outdated = useStore((s) =>
    s.transient !== null && s.transient.model_hash !== s.doc?.model_hash
  );
  const running = useStore((s) => s.transientRunning);
  const { runTransient, cancelTransient } = useStore.getState();
  const [stop, setStop] = useState("");
  const [step, setStep] = useState("");
  const [startup, setStartup] = useState(false);
  const [ramp, setRamp] = useState("");
  const [profiles, setProfiles] = useState(true);

  const tStop = stop.trim() === ""
    ? (suggested ?? 0.01)
    : parseQuantity(stop, "s");
  const tStep = step.trim() === ""
    ? (tStop ? tStop / 500 : null)
    : parseQuantity(step, "s");
  const rampValue = ramp.trim() === ""
    ? (tStop ? tStop / 100 : 1e-3)
    : parseQuantity(ramp, "s");
  const valid = tStop !== null && tStop > 0 && tStep !== null && tStep > 0 &&
    tStep <= tStop &&
    tStop / tStep <= 5000 &&
    (!startup || (rampValue !== null && rampValue >= 0));

  function run() {
    if (!valid || tStop === null || tStep === null) return;
    const config: TranConfig = {
      t_stop: tStop,
      t_step: tStep,
      startup_ramp: startup ? rampValue : null,
      use_profiles: profiles,
    };
    void runTransient(config);
  }

  const errors = output
    ? problems(t, { diagnostics: output.diagnostics }).filter((p) =>
      p.severity === "error"
    )
    : [];
  const shown = (v: number | null, fallback: number | null) =>
    formatQuantity(v ?? fallback);

  return (
    <section className="tab-panel timeline-panel">
      <div className="timeline-side">
        <h3>{t("transient.title")}</h3>
        <Field
          label={t("transient.stop")}
          help={t("help.transient.stop")}
          unit="s"
          placeholder={shown(null, suggested ?? 0.01)}
          value={stop}
          onCommit={(text) => {
            setStop(text);
            return text.trim() === "" || parseQuantity(text, "s") !== null;
          }}
        />
        <Field
          label={t("transient.step")}
          help={t("help.transient.step")}
          unit="s"
          placeholder={tStop ? formatQuantity(tStop / 500) : ""}
          value={step}
          onCommit={(text) => {
            setStep(text);
            return text.trim() === "" || parseQuantity(text, "s") !== null;
          }}
        />
        <label className="field check">
          <input
            type="checkbox"
            checked={startup}
            onChange={(e) => setStartup(e.target.checked)}
          />
          <span title={t("transient.startupHint")}>
            {t("transient.startup")}
          </span>
        </label>
        {startup && (
          <Field
            label={t("transient.ramp")}
            help={t("help.transient.ramp")}
            unit="s"
            placeholder={tStop ? formatQuantity(tStop / 100) : ""}
            value={ramp}
            onCommit={(text) => {
              setRamp(text);
              return text.trim() === "" || parseQuantity(text, "s") !== null;
            }}
          />
        )}
        <label title={t("help.transient.profiles")} className="field check">
          <input
            type="checkbox"
            checked={profiles}
            onChange={(e) => setProfiles(e.target.checked)}
          />
          <span>{t("transient.profiles")}</span>
        </label>
        <div className="sweep-actions">
          <button
            title={t("help.transient.run")}
            disabled={!valid || running}
            onClick={run}
          >
            {running ? t("calc.running") : t("transient.run")}
          </button>
          {running && (
            <button
              title={t("help.sweep.cancel")}
              onClick={() => void cancelTransient()}
            >
              {t("sweep.cancel")}
            </button>
          )}
        </div>
        {!valid && <p className="hint bad">{t("transient.invalid")}</p>}
        {output && (
          <p className="hint">
            {t("calc.timing", {
              ms: (output.elapsed_ms ?? 0).toFixed(0),
              attempts: 1,
            })}
          </p>
        )}
      </div>
      <div className="timeline-main">
        {errors.map((p) => (
          <p key={p.key} className="field-error">
            {p.text}
            {p.detail ? `: ${p.detail}` : ""}
          </p>
        ))}
        {output && outdated && (
          <p className="hint bad">{t("transient.outdated")}</p>
        )}
        {output && output.timeline.times.length > 0
          ? (
            <>
              <Curves timeline={output.timeline} />
              <Metrics
                voltages={output.metrics.voltages}
                currents={output.metrics.currents}
              />
            </>
          )
          : errors.length === 0 && (
            <p className="hint">{t("transient.empty")}</p>
          )}
      </div>
    </section>
  );
}
