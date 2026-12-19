import { useTranslation } from "react-i18next";
import Icon from "./Icons";
import { useMcp } from "./mcpStore";
import { useStore } from "./store";
import { formatPercent, formatSI } from "./units";

/** Counts of errors and warnings over engine diagnostics, formula problems and findings. */
function useProblemCounts(): { errors: number; warnings: number } {
  const doc = useStore((s) => s.doc);
  if (!doc) return { errors: 0, warnings: 0 };
  const diags = (doc.result?.diagnostics ?? []).filter((d) =>
    !d.code.startsWith("Formula")
  );
  const errors = doc.formula_errors.length +
    diags.filter((d) => d.severity === "Error").length +
    doc.findings.filter((f) => f.severity === "Error").length;
  const warnings = diags.filter((d) => d.severity === "Warning").length +
    doc.findings.filter((f) => f.severity === "Warning").length;
  return { errors, warnings };
}

export default function StatusBar() {
  const { t } = useTranslation();
  const doc = useStore((s) => s.doc);
  const calculating = useStore((s) => s.calculating);
  const { showPanel } = useStore.getState();
  const { errors, warnings } = useProblemCounts();
  const mcpOn = useMcp((s) => s.status?.running ?? false);
  const mcpConnected = useMcp((s) => s.connected);
  const result = doc?.result;
  const failed = result?.diagnostics.some((d) => d.severity === "Error") ?? false;
  const engine = result?.engine ? t(`settings.engines.${result.engine}`) : "?";

  return (
    <footer className="statusbar">
      <div className="st-l">
        <span>
          {t("tree.summary", {
            blocks: doc?.project.blocks.length ?? 0,
            wires: doc?.project.wires.length ?? 0,
          })}
        </span>
        <button
          className={`problems ${errors > 0 ? "has-errors" : warnings > 0 ? "has-warnings" : ""}`}
          title={`${t("diag.title")}\n${t("help.diag")}`}
          onClick={() => showPanel("problems")}
        >
          <Icon name="error" /> {errors}
          <Icon name="warning" /> {warnings}
        </button>
      </div>

      <div
        className={["kpis", doc?.result_stale ? "stale" : ""].join(" ")}
        aria-live="polite"
      >
        {result && !failed && (
          <>
            <span title={t("help.calc.sources")}>
              <small>{t("calc.sources")}</small>{" "}
              <b>{formatSI(result.summary.p_sources, "W")}</b>
            </span>
            <span title={t("help.calc.loads")}>
              <small>{t("calc.loads")}</small>{" "}
              <b>{formatSI(result.summary.p_loads, "W")}</b>
            </span>
            <span title={t("help.calc.loss")}>
              <small>{t("calc.loss")}</small>{" "}
              <b>{formatSI(result.summary.p_loss, "W")}</b>
            </span>
            <span title={t("help.calc.eta")}>
              <small>η</small> <b>{formatPercent(result.summary.eta)}</b>
            </span>
          </>
        )}
      </div>

      <div className="st-r" aria-live="polite">
        {mcpOn && (
          <span
            className={`mcp-indicator${mcpConnected ? " on" : ""}`}
            title={t("help.mcp.indicator")}
          >
            {mcpConnected ? t("mcp.indicatorOn") : t("mcp.indicatorIdle")}
          </span>
        )}
        {calculating
          ? (
            <>
              <span className="spinner" role="status" aria-label={t("calc.running")} />
              {t("calc.running")}
            </>
          )
          : result
          ? (
            <>
              <span className={`state-dot${doc?.result_stale ? " stale" : failed ? " failed" : ""}`} />
              {doc?.result_stale
                ? t("calc.stale")
                : t("calc.done", { engine, ms: (result.elapsed_ms ?? 0).toFixed(0) })}
            </>
          )
          : null}
      </div>
    </footer>
  );
}
