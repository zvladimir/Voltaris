import { useTranslation } from "react-i18next";
import Field from "./Field";
import {
  CELSIUS,
  crossSection,
  defaultGeometry,
  MATERIALS,
  METRES,
  MM,
  MM2,
  OHM_MM2_PER_M,
  parseSized,
  SHAPES,
  showSized,
} from "./geometry";
import type { Block, Geometry } from "./ipc";
import Section from "./Section";
import { useStore } from "./store";
import { formatSI } from "./units";

/**
 * The size of a cable or bus bar: shape and dimensions (or the cross-section), length, material
 * and temperature. The core computes the resistance from them; it appears as the block's
 * `resistance` parameter and cannot be typed in while the size is on.
 */
export default function GeometrySection({ block }: { block: Block }) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const g = block.geometry;
  const hasFormula = block.formulas?.resistance !== undefined;
  const set = (next: Geometry) =>
    void apply({ SetGeometry: { id: block.id, geometry: next } });

  /** A numeric field in a friendly unit; the SI value goes into `field` of the geometry. */
  const size = (
    key: keyof Geometry & string,
    units: typeof MM,
    label: string,
    help: string,
  ) => {
    if (!g) return null;
    return (
      <Field
        key={`${block.id}.${key}`}
        label={label}
        help={help}
        unit={units.default}
        value={showSized((g[key] as number | null) ?? 0, units)}
        onCommit={(text) => {
          const v = parseSized(text, units);
          if (v === null) return false;
          if (key !== "temperature" && v <= 0) return false;
          set({ ...g, [key]: v });
          return true;
        }}
      />
    );
  };

  return (
    <Section
      id="geometry"
      title={t("geometry.title")}
      help={t("help.geometry.title")}
      defaultOpen={g !== null}
      badge={g
        ? (
          <span className="count">
            {formatSI(block.params.resistance, "Ω")}
          </span>
        )
        : null}
    >
      <label className="setting" title={t("help.geometry.use")}>
        <span>{t("geometry.use")}</span>
        <input
          type="checkbox"
          checked={g !== null}
          disabled={g === null && hasFormula}
          onChange={(e) =>
            void apply({
              SetGeometry: {
                id: block.id,
                geometry: e.target.checked ? defaultGeometry() : null,
              },
            })}
        />
      </label>
      {g === null && hasFormula && (
        <p className="hint">{t("geometry.formulaFirst")}</p>
      )}
      {g && (
        <>
          <label className="setting" title={t("help.geometry.shape")}>
            {t("geometry.shape")}
            <select
              value={g.shape}
              onChange={(e) =>
                set({ ...g, shape: e.target.value as Geometry["shape"] })}
            >
              {SHAPES.map((s) => (
                <option key={s} value={s}>{t(`geometry.shapes.${s}`)}</option>
              ))}
            </select>
          </label>
          {g.shape === "Round" &&
            size(
              "diameter",
              MM,
              t("geometry.diameter"),
              t("help.geometry.diameter"),
            )}
          {g.shape === "Rect" && (
            <>
              {size("width", MM, t("geometry.width"), t("help.geometry.width"))}
              {size(
                "thickness",
                MM,
                t("geometry.thickness"),
                t("help.geometry.thickness"),
              )}
            </>
          )}
          {g.shape === "Area" &&
            size("area", MM2, t("geometry.area"), t("help.geometry.area"))}
          {size(
            "length",
            METRES,
            t("geometry.length"),
            t("help.geometry.length"),
          )}
          <label className="setting" title={t("help.geometry.material")}>
            {t("geometry.material")}
            <select
              value={g.material}
              onChange={(e) =>
                set({ ...g, material: e.target.value as Geometry["material"] })}
            >
              {MATERIALS.map((m) => (
                <option key={m} value={m}>
                  {t(`geometry.materials.${m}`)}
                </option>
              ))}
            </select>
          </label>
          {g.material === "Custom" && (
            <>
              {size(
                "resistivity",
                OHM_MM2_PER_M,
                t("geometry.resistivity"),
                t("help.geometry.resistivity"),
              )}
              <Field
                key={`${block.id}.temp_coeff`}
                label={t("geometry.tempCoeff")}
                help={t("help.geometry.tempCoeff")}
                unit="1/K"
                value={String(g.temp_coeff)}
                onCommit={(text) => {
                  const v = Number(text.replace(",", "."));
                  if (!Number.isFinite(v)) return false;
                  set({ ...g, temp_coeff: v });
                  return true;
                }}
              />
            </>
          )}
          {size(
            "temperature",
            CELSIUS,
            t("geometry.temperature"),
            t("help.geometry.temperature"),
          )}
          <dl className="results" title={t("help.geometry.result")}>
            <div>
              <dt>{t("geometry.sectionArea")}</dt>
              <dd>{showSized(crossSection(g), MM2)} mm²</dd>
            </div>
            <div>
              <dt>{t("geometry.resistance")}</dt>
              <dd>{formatSI(block.params.resistance, "Ω")}</dd>
            </div>
          </dl>
        </>
      )}
    </Section>
  );
}
