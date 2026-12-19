import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  CHOICES,
  COLOR_KEYS,
  type ColorKey,
  PRESETS,
  RANGES,
  sameStyle,
  type SchematicStyle,
} from "./schematicStyle";
import SchematicPreview from "./SchematicPreview";
import { styleById, useSettings } from "./settings";

const TABS = ["grid", "wires", "ports", "blocks", "colors"] as const;

type Edit = (f: (s: SchematicStyle) => SchematicStyle) => void;

function Choice<T extends string>({
  label,
  value,
  options,
  name,
  onChange,
}: {
  label: string;
  value: T;
  options: readonly T[];
  name: string;
  onChange: (v: T) => void;
}) {
  const { t } = useTranslation();
  return (
    <label className="setting" title={t(`help.schematic.${name}`)}>
      {label}
      <select value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => (
          <option key={o} value={o}>{t(`schematic.${name}.${o}`)}</option>
        ))}
      </select>
    </label>
  );
}

function Num({
  label,
  help,
  value,
  range: [min, max, step],
  onChange,
}: {
  label: string;
  help: string;
  value: number;
  range: readonly [number, number, number];
  onChange: (v: number) => void;
}) {
  return (
    <label className="setting" title={help}>
      {label}
      <span className="slider">
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
        />
        <output>{value}</output>
      </span>
    </label>
  );
}

function Check({
  label,
  help,
  value,
  onChange,
}: {
  label: string;
  help: string;
  value: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <label className="setting" title={help}>
      <span>{label}</span>
      <input
        type="checkbox"
        checked={value}
        onChange={(e) => onChange(e.target.checked)}
      />
    </label>
  );
}

/** "#rgb" / "#rrggbb" from a computed custom property, for the color input. */
function toHex(v: string): string {
  const m = v.trim().match(/^#([0-9a-f]{3}|[0-9a-f]{6})$/i);
  if (!m) return "#808080";
  const h = m[1].length === 3 ? [...m[1]].map((c) => c + c).join("") : m[1];
  return `#${h.toLowerCase()}`;
}

const COLOR_VAR: Record<ColorKey, string> = {
  bg: "--canvas",
  grid: "--grid",
  fg: "--fg",
  muted: "--muted",
  panel: "--panel",
  border: "--border",
  wire: "--wire",
  accent: "--accent",
  danger: "--danger",
  warn: "--warn",
  source: "--kind-source",
  converter: "--kind-converter",
  load: "--kind-load",
  passive: "--kind-passive",
};

/** All options of the schematic's look, a live preview, and presets / saved styles to start from. */
export default function SchematicStyleEditor() {
  const { t } = useTranslation();
  const base = useSettings((s) => s.schematicBase);
  const style = useSettings((s) => s.schematic);
  const userStyles = useSettings((s) => s.userStyles);
  const { chooseSchematic, editSchematic, saveSchematic, deleteSchematic } =
    useSettings.getState();
  const edit: Edit = editSchematic;
  const [tab, setTab] = useState<(typeof TABS)[number]>("grid");
  const [name, setName] = useState("");
  const preview = useRef<HTMLDivElement>(null);

  const saved = styleById(base, userStyles);
  const modified = !saved || !sameStyle(saved, style);
  const isUser = base in userStyles;
  const computed = preview.current?.querySelector(".sch-preview");
  const effective = (k: ColorKey) =>
    style.colors[k] ??
      toHex(
        computed
          ? getComputedStyle(computed).getPropertyValue(COLOR_VAR[k])
          : "",
      );

  return (
    <div className="schematic-editor">
      <div ref={preview} className="sch-preview-host">
        <SchematicPreview style={style} />
      </div>

      <div className="style-bar">
        <select
          title={t("help.schematic.start")}
          aria-label={t("schematic.start")}
          value={base}
          onChange={(e) => chooseSchematic(e.target.value)}
        >
          <optgroup label={t("schematic.presets")}>
            {Object.keys(PRESETS).map((id) => (
              <option key={id} value={id}>{t(`schematic.preset.${id}`)}</option>
            ))}
          </optgroup>
          {Object.keys(userStyles).length > 0 && (
            <optgroup label={t("schematic.saved")}>
              {Object.keys(userStyles).map((id) => (
                <option key={id} value={id}>{id}</option>
              ))}
            </optgroup>
          )}
        </select>
        {isUser && modified && (
          <button
            title={t("help.schematic.update")}
            onClick={() => saveSchematic(base)}
          >
            {t("schematic.update")}
          </button>
        )}
        <button
          title={t("help.schematic.revert")}
          disabled={!modified}
          onClick={() => chooseSchematic(base)}
        >
          {t("schematic.revert")}
        </button>
        {isUser && (
          <button
            title={t("help.schematic.delete")}
            onClick={() => deleteSchematic(base)}
          >
            {t("schematic.delete")}
          </button>
        )}
        <input
          className="grow"
          value={name}
          placeholder={t("schematic.namePlaceholder")}
          onChange={(e) => setName(e.target.value)}
        />
        <button
          title={t("help.schematic.saveAs")}
          disabled={!name.trim() || name.trim() in PRESETS}
          onClick={() => {
            saveSchematic(name);
            setName("");
          }}
        >
          {t("schematic.saveAs")}
        </button>
      </div>

      <div className="tabs" role="tablist">
        {TABS.map((k) => (
          <button
            key={k}
            role="tab"
            aria-selected={tab === k}
            className={tab === k ? "on" : ""}
            onClick={() => setTab(k)}
          >
            {t(`schematic.tab.${k}`)}
          </button>
        ))}
      </div>
      <div className="style-panel" role="tabpanel">
      {tab === "grid" && (
        <>
      <Check
        label={t("schematic.gridShow")}
        help={t("help.schematic.gridShow")}
        value={style.grid.show}
        onChange={(show) => edit((s) => ({ ...s, grid: { ...s.grid, show } }))}
      />
      <Choice
        label={t("schematic.tone.label")}
        name="tone"
        value={style.tone}
        options={CHOICES.tone}
        onChange={(tone) => edit((s) => ({ ...s, tone }))}
      />
      <Choice
        label={t("schematic.gridPattern.label")}
        name="gridPattern"
        value={style.grid.pattern}
        options={CHOICES.gridPattern}
        onChange={(pattern) =>
          edit((s) => ({ ...s, grid: { ...s.grid, pattern } }))}
      />
        </>
      )}
      {tab === "wires" && (
        <>
      <Num
        label={t("schematic.wireWidth")}
        help={t("help.schematic.wireWidth")}
        value={style.wire.width}
        range={RANGES.wireWidth}
        onChange={(width) =>
          edit((s) => ({ ...s, wire: { ...s.wire, width } }))}
      />
      <Choice
        label={t("schematic.dash.label")}
        name="dash"
        value={style.wire.dash}
        options={CHOICES.dash}
        onChange={(dash) => edit((s) => ({ ...s, wire: { ...s.wire, dash } }))}
      />
      <Choice
        label={t("schematic.corner.label")}
        name="corner"
        value={style.wire.corner}
        options={CHOICES.corner}
        onChange={(corner) =>
          edit((s) => ({ ...s, wire: { ...s.wire, corner } }))}
      />
      {style.wire.corner === "rounded" && (
        <Num
          label={t("schematic.wireRadius")}
          help={t("help.schematic.wireRadius")}
          value={style.wire.radius}
          range={RANGES.wireRadius}
          onChange={(radius) =>
            edit((s) => ({ ...s, wire: { ...s.wire, radius } }))}
        />
      )}
      <Choice
        label={t("schematic.crossing.label")}
        name="crossing"
        value={style.wire.crossing}
        options={CHOICES.crossing}
        onChange={(crossing) =>
          edit((s) => ({ ...s, wire: { ...s.wire, crossing } }))}
      />
      {style.wire.crossing !== "none" && (
        <Num
          label={t("schematic.hop")}
          help={t("help.schematic.hop")}
          value={style.wire.hop}
          range={RANGES.hop}
          onChange={(hop) => edit((s) => ({ ...s, wire: { ...s.wire, hop } }))}
        />
      )}
      <Choice
        label={t("schematic.junction.label")}
        name="junction"
        value={style.junction.shape}
        options={CHOICES.junction}
        onChange={(shape) =>
          edit((s) => ({ ...s, junction: { ...s.junction, shape } }))}
      />
      {style.junction.shape !== "none" && (
        <Num
          label={t("schematic.junctionSize")}
          help={t("help.schematic.junctionSize")}
          value={style.junction.size}
          range={RANGES.junctionSize}
          onChange={(size) =>
            edit((s) => ({ ...s, junction: { ...s.junction, size } }))}
        />
      )}

        </>
      )}
      {tab === "ports" && (
        <>
      <Choice
        label={t("schematic.port.label")}
        name="port"
        value={style.port.shape}
        options={CHOICES.port}
        onChange={(shape) =>
          edit((s) => ({ ...s, port: { ...s.port, shape } }))}
      />
      <Choice
        label={t("schematic.portFill.label")}
        name="portFill"
        value={style.port.fill}
        options={CHOICES.portFill}
        onChange={(fill) => edit((s) => ({ ...s, port: { ...s.port, fill } }))}
      />
      <Num
        label={t("schematic.portSize")}
        help={t("help.schematic.portSize")}
        value={style.port.size}
        range={RANGES.portSize}
        onChange={(size) => edit((s) => ({ ...s, port: { ...s.port, size } }))}
      />

        </>
      )}
      {tab === "blocks" && (
        <>
      <Choice
        label={t("schematic.marker.label")}
        name="marker"
        value={style.block.marker}
        options={CHOICES.marker}
        onChange={(marker) =>
          edit((s) => ({ ...s, block: { ...s.block, marker } }))}
      />
      <Num
        label={t("schematic.blockRadius")}
        help={t("help.schematic.blockRadius")}
        value={style.block.radius}
        range={RANGES.blockRadius}
        onChange={(radius) =>
          edit((s) => ({ ...s, block: { ...s.block, radius } }))}
      />
      <Num
        label={t("schematic.blockBorder")}
        help={t("help.schematic.blockBorder")}
        value={style.block.border}
        range={RANGES.blockBorder}
        onChange={(border) =>
          edit((s) => ({ ...s, block: { ...s.block, border } }))}
      />
      <Choice
        label={t("schematic.font.label")}
        name="font"
        value={style.block.font}
        options={CHOICES.font}
        onChange={(font) =>
          edit((s) => ({ ...s, block: { ...s.block, font } }))}
      />
      <Check
        label={t("schematic.transparent")}
        help={t("help.schematic.transparent")}
        value={style.block.transparent}
        onChange={(transparent) =>
          edit((s) => ({ ...s, block: { ...s.block, transparent } }))}
      />
      <Check
        label={t("schematic.shadow")}
        help={t("help.schematic.shadow")}
        value={style.block.shadow}
        onChange={(shadow) =>
          edit((s) => ({ ...s, block: { ...s.block, shadow } }))}
      />

        </>
      )}
      {tab === "colors" && (
        <>
      <div className="color-grid">
          {COLOR_KEYS.map((k) => (
        <div className="setting" key={k} title={t("help.schematic.colorRow")}>
          {t(`schematic.color.${k}`)}
          <span className="row">
            {style.colors[k] === undefined && (
              <small>{t("schematic.auto")}</small>
            )}
            <input
              type="color"
              value={effective(k)}
              onChange={(e) =>
                edit((s) => ({
                  ...s,
                  colors: { ...s.colors, [k]: e.target.value },
                }))}
            />
            <button
              disabled={style.colors[k] === undefined}
              title={t("schematic.autoHint")}
              onClick={() =>
                edit((s) => {
                  const { [k]: _gone, ...colors } = s.colors;
                  return { ...s, colors };
                })}
            >
              {t("schematic.auto")}
            </button>
          </span>
        </div>
      ))}
      </div>

        </>
      )}
      </div>
    </div>
  );
}
