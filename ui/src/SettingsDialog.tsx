import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { EngineKind } from "./ipc";
import { resetDockLayout } from "./dock/layout";
import { useSidePanels } from "./sidePanels";
import { LANGUAGES } from "./language";
import { THEME_PREVIEW, THEMES, useSettings } from "./settings";
import Switch from "./Switch";
import { useStore } from "./store";

// Loaded when the dialog first opens: the app starts without it.
const McpSettings = lazy(() => import("./McpSettings"));
const SchematicStyleEditor = lazy(() => import("./SchematicStyleEditor"));

/** A small picture of a theme: the canvas with a panel, an accent and a border chip. */
function ThemePreview({ theme }: { theme: (typeof THEMES)[number] }) {
  const p = THEME_PREVIEW[theme === "system" ? "light" : theme];
  const q = THEME_PREVIEW.dark;
  const chips = (c: typeof p) =>
    [c.panel, c.accent, c.border].map((x, i) => (
      <i key={i} style={{ background: x }} />
    ));
  return (
    <span
      className="th-p"
      style={{
        background: theme === "system"
          ? `linear-gradient(90deg, ${p.canvas} 50%, ${q.canvas} 50%)`
          : p.canvas,
      }}
    >
      {chips(theme === "system" ? { ...p, border: q.border } : p)}
    </span>
  );
}

/** Preferences that belong to this machine, not to the project. */
export default function SettingsDialog() {
  const { t } = useTranslation();
  const open = useSettings((s) => s.open);
  const language = useSettings((s) => s.language);
  const theme = useSettings((s) => s.theme);
  const auto = useStore((s) => s.auto);
  const engine = useSettings((s) => s.engine);
  const showMinimap = useSettings((s) => s.showMinimap);
  const engines = useStore((s) => s.engines);
  const comparison = useStore((s) => s.engineComparison);
  const comparing = useStore((s) => s.comparingEngines);
  const close = useRef<HTMLButtonElement>(null);
  const [tab, setTab] = useState<"general" | "schematic" | "mcp">("general");

  useEffect(() => {
    if (open) void useStore.getState().loadEngines();
  }, [open]);

  useEffect(() => {
    if (open) queueMicrotask(() => close.current?.focus());
  }, [open]);
  if (!open) return null;

  const shut = () => useSettings.getState().setOpen(false);

  return (
    <div className="overlay" onMouseDown={shut}>
      <div
        className="settings"
        role="dialog"
        aria-label={t("settings.title")}
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.key === "Escape" && shut()}
      >
        <h2>{t("settings.title")}</h2>
        <div className="tabs" role="tablist">
          {(["general", "schematic", "mcp"] as const).map((k) => (
            <button
              key={k}
              role="tab"
              aria-selected={tab === k}
              className={tab === k ? "on" : ""}
              onClick={() => setTab(k)}
            >
              {t(`settings.tabs.${k}`)}
            </button>
          ))}
        </div>
        <div className="settings-body">
          {tab === "general" && (
            <>
        <label className="setting" title={t("help.settings.language")}>
          {t("settings.language")}
          <select
            value={language}
            onChange={(e) =>
              useSettings.getState().setLanguage(
                e.target.value as (typeof LANGUAGES)[number]["id"],
              )}
          >
            {LANGUAGES.map((l) => (
              <option key={l.id} value={l.id}>{l.name}</option>
            ))}
          </select>
        </label>
        <div className="theme-setting" title={t("help.settings.theme")}>
          <h3>{t("settings.theme")}</h3>
          <div
            className="themes"
            role="radiogroup"
            aria-label={t("settings.theme")}
          >
            {THEMES.map((v) => (
              <button
                key={v}
                type="button"
                role="radio"
                aria-checked={theme === v}
                className={theme === v ? "th on" : "th"}
                onClick={() => useSettings.getState().setTheme(v)}
              >
                <ThemePreview theme={v} />
                <b>{t(`settings.themes.${v}`)}</b>
                <small>{t(`settings.themeNotes.${v}`)}</small>
              </button>
            ))}
          </div>
        </div>
        <label className="setting" title={t("help.settings.engine")}>
          {t("settings.engine")}
          <select
            value={engine}
            onChange={(e) =>
              void useStore.getState().setEngine(e.target.value as EngineKind)}
          >
            {(["Voltaris", "Ngspice"] as const).map((k) => (
              <option
                key={k}
                value={k}
                disabled={!engines.find((i) => i.kind === k)?.available &&
                  k !== engine}
              >
                {t(`settings.engines.${k}`)}
                {engines.find((i) => i.kind === k)?.available === false
                  ? ` (${t("settings.engineUnavailable")})`
                  : ""}
              </option>
            ))}
          </select>
        </label>
        <div className="setting" title={t("help.settings.compare")}>
          {t("settings.compare.title")}
          <button
            disabled={comparing}
            onClick={() => void useStore.getState().compareEngines()}
          >
            {comparing ? t("settings.compare.running") : t("settings.compare.run")}
          </button>
        </div>
        {comparison && (
          <div className="compare-result">
            <p>
              {t("settings.compare.summary", {
                blocks: comparison.blocks,
                differences: comparison.differences.length,
                ngspice: (comparison.ngspice_ms ?? 0).toFixed(0),
                voltaris: (comparison.voltaris_ms ?? 0).toFixed(0),
              })}
            </p>
            {comparison.differences.length > 0 && (
              <table>
                <thead>
                  <tr>
                    <th>{t("settings.compare.block")}</th>
                    <th>{t("settings.compare.quantity")}</th>
                    <th>ngspice</th>
                    <th>Voltaris</th>
                  </tr>
                </thead>
                <tbody>
                  {comparison.differences.slice(0, 20).map((d, i) => (
                    <tr key={i}>
                      <td>{d.name}</td>
                      <td>{d.quantity}</td>
                      <td>{d.ngspice?.toPrecision(6) ?? "–"}</td>
                      <td>{d.voltaris?.toPrecision(6) ?? "–"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        )}
        <div className="setting set-row" title={t("calc.autoHint")}>
          <div>
            <b>{t("calc.autoRow")}</b>
            <small>{t("calc.autoLong")}</small>
          </div>
          <Switch
            checked={auto}
            label={t("calc.autoRow")}
            onChange={(on) => useStore.getState().setAuto(on)}
          />
        </div>
        <label className="setting" title={t("help.settings.minimap")}>
          <span>{t("settings.minimap")}</span>
          <input
            type="checkbox"
            checked={showMinimap}
            onChange={(e) => useSettings.getState().setShowMinimap(e.target.checked)}
          />
        </label>
        <div className="setting" title={t("help.settings.layout")}>
          {t("settings.layout")}
          <button
            onClick={() =>
            {
                useSidePanels.getState().set({
                  libraryWidth: 272,
                  leftCollapsed: false,
                  rightCollapsed: false,
                  inspectorWidth: 336,
                });
                resetDockLayout();
              }}
          >
            {t("settings.resetLayout")}
          </button>
        </div>
            </>
          )}
          {tab === "mcp" && (
            <Suspense fallback={null}>
              <McpSettings />
            </Suspense>
          )}
          {tab === "schematic" && (
        <Suspense fallback={null}>
          <SchematicStyleEditor />
        </Suspense>
          )}
        </div>
        <div className="actions">
          <button ref={close} onClick={shut}>{t("settings.close")}</button>
        </div>
      </div>
    </div>
  );
}
