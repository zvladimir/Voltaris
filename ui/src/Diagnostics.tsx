import { useTranslation } from "react-i18next";
import { type Problem, problems } from "./problems";
import Reliability from "./Reliability";
import { useStore } from "./store";

/** The list of problems in the panel. */
export default function Diagnostics(
  { emptyHint }: { emptyHint?: string } = {},
) {
  const { t } = useTranslation();
  const result = useStore((s) => s.doc?.result);
  const findings = useStore((s) => s.doc?.findings);
  const formulaErrors = useStore((s) => s.doc?.formula_errors);
  const blocks = useStore((s) => s.doc?.project.blocks);
  const focus = useStore((s) => s.focusBlock);
  const reliability = useStore((s) => s.reliability);
  const reliabilityHash = useStore((s) => s.reliabilityHash);
  const hash = useStore((s) => s.doc?.model_hash);

  const rows = problems(t, {
    diagnostics: result?.diagnostics,
    findings,
    formulaErrors,
  });
  const faults = (
    <Reliability
      report={reliability}
      stale={reliability !== null && reliabilityHash !== hash}
    />
  );
  if (rows.length === 0) {
    return emptyHint ? (
      <>
        <p className="hint">{emptyHint}</p>
        {faults}
      </>
    ) : faults;
  }

  const count = (s: Problem["severity"]) =>
    rows.filter((r) => r.severity === s).length;
  return (
    <section className="diagnostics">
      <h3>
        {t("diag.title")}{" "}
        <span className="counts">
          {count("error") > 0 && <b className="bad">{count("error")}</b>}
          {count("warning") > 0 && <b className="warn">{count("warning")}</b>}
          {count("info") > 0 && <b>{count("info")}</b>}
        </span>
      </h3>
      <ul>
        {rows.map((r) => {
          const block = blocks?.find((b) => b.id === r.block);
          return (
            <li key={r.key} className={`is-${r.severity}`}>
              {block && (
                <button
                  className="link"
                  onClick={() => focus(block.id)}
                >
                  {block.name}
                </button>
              )} {r.text}
              {r.hint && <p className="problem-hint">{r.hint}</p>}
              {r.detail && <pre>{r.detail}</pre>}
            </li>
          );
        })}
      </ul>
      {faults}
    </section>
  );
}
