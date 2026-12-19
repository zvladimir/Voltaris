import { Fragment } from "react";
import { useTranslation } from "react-i18next";
import type { FaultReport } from "./ipc";
import { problems } from "./problems";
import { useStore } from "./store";

/**
 * Reliability of the last calculation: the cut sets of several blocks and the fault
 * consequences that the single-point findings do not already tell. It is calculated together
 * with the operating point, so there is no button here; `stale` says the scheme changed after
 * the report.
 */
export default function Reliability(
  { report, stale }: { report: FaultReport | null; stale: boolean },
) {
  const { t } = useTranslation();
  const blocks = useStore((s) => s.doc?.project.blocks);
  const findings = useStore((s) => s.doc?.findings);
  const focus = useStore((s) => s.focusBlock);
  const name = (id: string) => blocks?.find((b) => b.id === id)?.name ?? id.slice(0, 8);
  const link = (id: string) => (
    <button className="link" onClick={() => focus(id)}>{name(id)}</button>
  );
  /** `A`, `A и B`, `A, B и C`, every name a link. */
  const linked = (ids: string[]) =>
    ids.map((id, i) => (
      <Fragment key={id}>
        {i > 0 && (i === ids.length - 1 ? ` ${t("reliability.and")} ` : ", ")}
        {link(id)}
      </Fragment>
    ));

  if (!report) return <p className="hint">{t("reliability.empty")}</p>;

  // A single point of failure is already a finding above; repeating it here (and again as the
  // fault of the same block) only makes the report harder to read.
  const singles = new Set(
    report.cut_sets.filter((c) => c.blocks.length === 1).map((c) => c.load),
  );
  const cuts = report.cut_sets.filter(
    (c) => c.blocks.length > 1 && !singles.has(c.load),
  );
  const byLoad = new Map<string, string[][]>();
  for (const cut of cuts) {
    const list = byLoad.get(cut.load) ?? [];
    list.push(cut.blocks);
    byLoad.set(cut.load, list);
  }
  // Fuses already over their limit in the base scheme are not part of the cascade.
  const alreadyOver = [
    ...new Set(
      (findings ?? [])
        .filter((f) =>
          f.code === "LimitExceeded" && f.key === "i_in_max" && f.block !== null
        )
        .map((f) => f.block as string)
        .filter((id) => blocks?.find((b) => b.id === id)?.kind === "Fuse"),
    ),
  ];


  return (
    <section className="reliability">
      <h4>{t("reliability.title")}</h4>
      <p className="hint">
        {t("reliability.hint")}
        {" · "}
        {t("reliability.elapsed", { ms: (report.elapsed_ms ?? 0).toFixed(0) })}
        {report.truncated && ` · ${t("reliability.truncated")}`}
      </p>
      {stale && <p className="hint bad">{t("reliability.stale")}</p>}

      <h4>{t("reliability.cutSets")}</h4>
      <p className="hint">{t("reliability.cutSetsHint")}</p>
      {singles.size > 0 && <p className="hint">{t("reliability.singlesAbove")}</p>}
      {byLoad.size === 0
        ? <p className="hint">{t("reliability.noCutSets")}</p>
        : (
          <ul className="reliability-list">
            {[...byLoad].map(([load, sets]) => (
              <li key={load}>
                {link(load)}
                {": "}
                {t("reliability.cutWhen")}
                <ul>
                  {sets.map((ids) => (
                    <li key={ids.join(",")}>{linked(ids)}</li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        )}

      <h4>{t("reliability.faults")}</h4>
      {alreadyOver.length > 0 && (
        <p className="hint">
          {t("reliability.alreadyOver")} {linked(alreadyOver)}
        </p>
      )}
      {report.faults.length === 0
        ? <p className="hint">{t("reliability.noFaults")}</p>
        : (
          <div className="reliability-table-wrap">
            <table className="reliability-matrix">
              <thead>
                <tr>
                  <th>{t("reliability.fault")}</th>
                  <th>{t("reliability.tripped")}</th>
                  <th>{t("reliability.unpowered")}</th>
                  <th>{t("reliability.newLimits")}</th>
                  <th>{t("reliability.calculation")}</th>
                </tr>
              </thead>
              <tbody>
                {report.faults.map((f) => (
                  <tr key={`${f.block}:${f.mode}`}>
                    <td>
                      <b>{t(`reliability.${f.mode.toLowerCase()}`)}</b>{" "}
                      {link(f.block)}
                    </td>
                    <td>{f.tripped.length > 0 ? linked(f.tripped) : "—"}</td>
                    <td>
                      {!f.calculated
                        ? "?"
                        : f.electrical_lost_loads.length > 0
                        ? linked(f.electrical_lost_loads)
                        : "—"}
                    </td>
                    <td>
                      {f.new_findings.length > 0
                        ? problems(t, { findings: f.new_findings })
                          .map((p) => p.text)
                          .join("; ")
                        : "—"}
                    </td>
                    <td>
                      {f.calculated
                        ? t("reliability.ok")
                        : t("reliability.noResult")}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
    </section>
  );
}
