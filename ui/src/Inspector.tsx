import { useTranslation } from "react-i18next";
import Field from "./Field";
import GeometrySection from "./GeometrySection";
import Section from "./Section";
import Variables from "./Variables";
import { curvesToText, textToCurves } from "./curves";
import { resultRows } from "./results";
import { formatSI } from "./units";
import { useSidePanels } from "./sidePanels";
import { useStore } from "./store";
import Icon from "./Icons";
import { ChartInspector } from "./inspector/ChartInspector";
import { EnabledToggle, ParamField } from "./inspector/ParamField";
import { TableInspector } from "./inspector/TableInspector";
import { PageInspector } from "./inspector/PageInspector";
import { TextInspector } from "./inspector/TextInspector";
import {
  ComponentInfo,
  ConnectorPins,
  CustomSection,
  DiodeSection,
  Limits,
  ProfileSelect,
} from "./inspector/blockSections";
import CurveEditor from "./inspector/CurveEditor";
import { CurvesField } from "./inspector/fields";

/** Folds the properties panel to a rail (Ctrl+Alt+B). */
function FoldButton() {
  const { t } = useTranslation();
  return (
    <button
      className="icon-button fold"
      title={`${t("layout.hideInspector")} (Ctrl+Alt+B)`}
      aria-label={t("layout.hideInspector")}
      onClick={() => useSidePanels.getState().set({ rightCollapsed: true })}
    >
      <Icon name="panelRight" />
    </button>
  );
}

/** The four numbers of a block that get a tile of their own; the voltages and currents stay a list. */
const TILES = ["p_in", "p_out", "p_loss", "eta"];

export default function Inspector() {
  const { t } = useTranslation();
  const block = useStore((s) =>
    s.doc?.project.blocks.find((b) => b.id === s.selected)
  );
  const chart = useStore((s) =>
    s.doc?.project.charts.find((c) => c.id === s.selected)
  );
  const page = useStore((s) =>
    s.doc?.project.pages.find((x) => x.id === s.selected)
  );
  const textField = useStore((s) =>
    s.doc?.project.texts.find((x) => x.id === s.selected)
  );
  const table = useStore((s) =>
    s.doc?.project.tables.find((x) => x.id === s.selected)
  );
  const result = useStore((s) => s.doc?.result?.blocks[s.selected ?? ""]);
  const stale = useStore((s) => s.doc?.result_stale ?? false);
  const { apply } = useStore.getState();

  const head = (title: string) => (
    <div className="panel-head">
      <h2>{title}</h2>
      <FoldButton />
    </div>
  );

  if (page) {
    return (
      <aside className="inspector">
        {head(t("pagew.title"))}
        <div className="inspector-body">
          <PageInspector page={page} />
        </div>
      </aside>
    );
  }

  if (textField) {
    return (
      <aside className="inspector">
        {head(t("textw.title"))}
        <div className="inspector-body">
          <TextInspector text={textField} />
        </div>
      </aside>
    );
  }

  if (table) {
    return (
      <aside className="inspector">
        {head(t("tablew.title"))}
        <div className="inspector-body">
          <TableInspector table={table} />
        </div>
      </aside>
    );
  }

  if (chart) {
    return (
      <aside className="inspector">
        {head(t("chartw.title"))}
        <div className="inspector-body">
          <ChartInspector chart={chart} />
        </div>
      </aside>
    );
  }

  if (!block) {
    return (
      <aside className="inspector">
        {head(t("inspector.title"))}
        <div className="inspector-body">
          <p className="hint">{t("inspector.empty")}</p>
          <Variables />
        </div>
      </aside>
    );
  }

  const rows = result ? resultRows(result) : [];
  // How much of the output current limit the block uses (a bar under the result tiles).
  const maxOut = block.limits?.i_out_max;
  const load = result?.i_out != null && maxOut != null && maxOut > 0
    ? { now: result.i_out, max: maxOut, share: result.i_out / maxOut }
    : null;
  return (
    <aside className="inspector">
      <div className="panel-head block-head">
        <FoldButton />
        <small>{t("inspector.selectedBlock")}</small>
        <h2>
          <span>{block.name}</span>
          <span className={`role-chip kind-${block.kind}`}>
            <i />
            {t(`block.${block.kind}`)}
          </span>
        </h2>
      </div>
      <div className="inspector-body">
        {rows.length > 0 && (
          <Section
            id="results"
            title={t("inspector.results")}
            help={t("help.inspector.results")}
          >
            <div className={stale ? "stats stale" : "stats"}>
              {rows.filter((r) => TILES.includes(r.key)).map((row) => {
                const [num, ...unit] = row.value.split(" ");
                return (
                  <div className="stat" key={row.key}>
                    <span>{t(`result.${row.key}`)}</span>
                    <b>{num} <i>{unit.join(" ")}</i></b>
                  </div>
                );
              })}
            </div>
            {load && (
              <>
                <div
                  className={`meter ${
                    load.share > 1 ? "danger" : load.share > 0.8 ? "warn" : ""
                  }`}
                  role="meter"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={Math.round(load.share * 100)}
                >
                  <i style={{ width: `${Math.min(load.share, 1) * 100}%` }} />
                </div>
                <p className="hint">
                  {t("inspector.outputLoad", {
                    now: formatSI(load.now, "A"),
                    max: formatSI(load.max, "A"),
                    pct: Math.round(load.share * 100),
                  })}
                </p>
              </>
            )}
            <dl className={stale ? "results stale" : "results"}>
              {rows.filter((r) => !TILES.includes(r.key)).map((row) => (
                <div key={row.key}>
                  <dt>{t(`result.${row.key}`)}</dt>
                  <dd>{row.value}</dd>
                </div>
              ))}
            </dl>
          </Section>
        )}
        <Section id="params" title={t("inspector.parameters")}>
          <Field
            key={`${block.id}.name`}
            label={t("inspector.name")}
            unit=""
            value={block.name}
            onCommit={(name) => {
              const trimmed = name.trim();
              if (trimmed === "") return false;
              void apply({ Rename: { id: block.id, name: trimmed } });
              return true;
            }}
          />
          {block.kind !== "Junction" && (
            <EnabledToggle key={`${block.id}.enabled`} block={block} />
          )}
          {Object.keys(block.params).filter((key) =>
            !(key === "resistance" && block.geometry)
          ).map((key) =>
            block.kind === "Connector" && key === "pins"
              ? <ConnectorPins key={`${block.id}.${key}`} block={block} />
              : (
                <ParamField
                  key={`${block.id}.${key}`}
                  block={block}
                  paramKey={key}
                />
              )
          )}
        </Section>
        {block.kind === "Cable" && <GeometrySection block={block} />}
        {block.kind === "Converter" && (
          <Section
            id="curves"
            title={t("inspector.curves")}
            help={t("help.inspector.curves")}
            defaultOpen={(block.curves ?? []).length > 0}
          >
            <CurveEditor key={`${block.id}.curveplot`} block={block} />
            <details className="ce-text">
              <summary>{t("curve.asText")}</summary>
              <CurvesField
              key={`${block.id}.curves`}
              label=""
              hint={t("inspector.curvesHint")}
              value={curvesToText(block.curves ?? [])}
              onCommit={(text) => {
                const curves = textToCurves(text);
                if (curves === null) return false;
                void apply({ SetCurves: { id: block.id, curves } });
                return true;
              }}
              />
            </details>
          </Section>
        )}
        {block.kind === "Load" && <ProfileSelect block={block} />}
        {block.kind === "Oring" && <DiodeSection block={block} />}
        {block.kind === "Custom" && <CustomSection block={block} />}
        <Limits block={block} />
        <ComponentInfo key={`${block.id}.component`} block={block} />
      </div>
    </aside>
  );
}
