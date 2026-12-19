import { shortcutLabel } from "./shortcuts";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import Icon from "./Icons";
import OverflowRow from "./OverflowRow";
import { alignToGrid } from "./align";
import { openBugReport } from "./bugReport";
import { commonGroup } from "./groups";
import { openHelpWindow } from "./helpWindow";
import { useSettings } from "./settings";
import { useStore } from "./store";

const DONATE_URL = "https://boosty.to/desialsi";

function fileName(path: string | null | undefined): string {
  return path ? (path.split(/[\\/]/).pop() ?? path) : "";
}

type IconName = Parameters<typeof Icon>[0]["name"];

/** Tall button: the icon above its label; the frame shows on hover only. */
function Big({
  icon,
  label,
  name: full,
  shortcut,
  help,
  disabled,
  className,
  onClick,
}: {
  icon: IconName;
  label: string;
  /** The full name for the tooltip when the label is short. */
  name?: string;
  shortcut?: string;
  /** What the button does, in a sentence. */
  help?: string;
  disabled?: boolean;
  className?: string;
  onClick: () => void;
}) {
  const name = shortcut ? `${full ?? label} (${shortcut})` : (full ?? label);
  return (
    <button
      className={`hbtn ${className ?? ""}`}
      title={help ? `${name}\n${help}` : name}
      disabled={disabled}
      onClick={onClick}
    >
      <Icon name={icon} />
      <span>{label}</span>
    </button>
  );
}

/**
 * The top bar: files, history, the calculation, the editing tools of the schematic, and on the
 * right the program's own buttons. A narrow window puts the editing tools on a second row.
 * Cut, copy, paste and delete are keys only (Ctrl+X, Ctrl+C, Ctrl+V, Del).
 */
export default function TopBar() {
  const { t } = useTranslation();
  const doc = useStore((s) => s.doc);
  const error = useStore((s) => s.error);
  const auto = useStore((s) => s.auto);
  const calculating = useStore((s) => s.calculating);
  const hasBlocks = useStore((s) => s.selection.nodes.length > 0);
  const inGroup = useStore((s) =>
    s.doc ? commonGroup(s.doc.project, s.selection.nodes) !== null : false
  );
  const canGroup = useStore((s) =>
    s.doc?.project.blocks.some((b) =>
      !b.group && s.selection.nodes.includes(b.id)
    ) ?? false
  );
  const st = useStore.getState();
  const title = doc?.path ? fileName(doc.path) : t("file.untitled");

  return (
    <header className="topbar">
      <div className="tb-main">
        <div className="brand-row">
          <span className="logo" aria-hidden="true">
            <Icon name="bolt" />
          </span>
          <div className="brand-block">
            <strong className="brand">{t("app.title")}</strong>
            <span className="doc-title" title={doc?.path ?? ""}>
              {title}
              {doc?.dirty && (
                <span className="dirty" title={t("file.unsaved")}>●</span>
              )}
            </span>
          </div>
        </div>
        <OverflowRow>
        <Big
          icon="newFile"
          label={t("file.new")}
          shortcut={shortcutLabel("new")}
          help={t("help.file.new")}
          onClick={() => void st.newProject()}
        />
        <Big
          icon="open"
          label={t("file.openShort")}
          name={t("file.open")}
          shortcut={shortcutLabel("open")}
          help={t("help.file.open")}
          onClick={() => void st.openProject()}
        />
        <Big
          icon="save"
          label={t("file.save")}
          shortcut={shortcutLabel("save")}
          help={t("help.file.save")}
          onClick={() => void st.saveProject()}
        />
        <Big
          icon="saveAs"
          label={t("file.saveAsShort")}
          name={t("file.saveAs")}
          shortcut={shortcutLabel("saveAs")}
          help={t("help.file.saveAs")}
          onClick={() => void st.saveProject(true)}
        />
        <Big
          icon="export"
          label={t("export.button")}
          help={t("help.export.button")}
          disabled={!doc?.project.blocks.length}
          onClick={() => st.setExportOpen(true)}
        />
        <span className="vsep" />
        <Big
          icon="undo"
          label={t("edit.undo")}
          shortcut={shortcutLabel("undo")}
          disabled={!doc?.can_undo}
          onClick={() => void st.undo()}
        />
        <Big
          icon="redo"
          label={t("edit.redo")}
          shortcut={shortcutLabel("redo")}
          disabled={!doc?.can_redo}
          onClick={() => void st.redo()}
        />
        <span className="vsep" />
        {auto
          ? (
            <span
              className="hbtn calc-status"
              role="status"
              title={t("calc.autoHint")}
            >
              <Icon name={calculating ? "play" : "auto"} />
              <span>{calculating ? t("calc.running") : t("calc.autoStatus")}</span>
            </span>
          )
          : (
            <Big
              className="calc"
              icon="play"
              label={calculating ? t("calc.running") : t("calc.run")}
              shortcut={shortcutLabel("calculate")}
              help={t("help.calc.run")}
              disabled={calculating}
              onClick={() => void st.calculate()}
            />
          )}
        <span className="vsep" />
        <Big
          icon="align"
          label={t("edit.alignShort")}
          name={t("edit.align")}
          help={t("help.edit.align")}
          disabled={!hasBlocks && !doc?.project.blocks.length}
          onClick={() => void alignToGrid()}
        />
        <Big
          icon="group"
          label={t("group.group")}
          shortcut={shortcutLabel("group")}
          help={t("help.group.group")}
          disabled={!canGroup}
          onClick={() => void st.groupSelection()}
        />
        <Big
          icon="clone"
          label={t("group.cloneShort")}
          name={t("group.clone")}
          shortcut={shortcutLabel("cloneGroup")}
          help={t("help.group.clone")}
          disabled={!inGroup}
          onClick={() => void st.cloneGroup()}
        />
        <Big
          icon="ungroup"
          label={t("group.ungroup")}
          shortcut={shortcutLabel("ungroup")}
          help={t("help.group.ungroup")}
          disabled={!inGroup}
          onClick={() => void st.ungroup()}
        />
        <span className="vsep" />
        <Big
          icon="chart"
          label={t("chartw.short")}
          name={t("chartw.add")}
          help={t("help.chartw.add")}
          onClick={() => void st.addChart()}
        />
        <Big
          icon="table"
          label={t("tablew.short")}
          name={t("tablew.add")}
          help={t("help.tablew.add")}
          onClick={() => void st.addTable()}
        />
        <Big
          icon="text"
          label={t("textw.short")}
          name={t("textw.add")}
          help={t("help.textw.add")}
          onClick={() => void st.addText()}
        />
        <Big
          icon="page"
          label={t("pagew.short")}
          name={t("pagew.add")}
          help={t("help.pagew.add")}
          onClick={() => void st.addPage()}
        />
        </OverflowRow>
      </div>

      {error && (
        <span className="error tb-error" role="alert">
          {error}
          <button
            className="mini"
            aria-label={t("inspector.cancel")}
            onClick={() => useStore.setState({ error: null })}
          >
            ×
          </button>
        </span>
      )}

      <div className="tb-right">
        <Big
          icon="bug"
          label={t("bug.button")}
          shortcut={shortcutLabel("bugReport")}
          help={t("help.bug.button")}
          onClick={() => void openBugReport()}
        />
        <Big
          icon="gear"
          label={t("settings.button")}
          help={t("help.settings.button")}
          onClick={() => useSettings.getState().setOpen(true)}
        />
        <Big
          icon="help"
          label={t("manual.button")}
          shortcut={shortcutLabel("help")}
          help={t("help.manual.button")}
          onClick={() =>
            void openHelpWindow().catch((e) =>
              useStore.setState({ error: String(e) })
            )}
        />
        <Big
          className="donate"
          icon="heart"
          label={t("donate.button")}
          help={t("help.donate.button")}
          onClick={() =>
            openUrl(DONATE_URL).catch((e) =>
              useStore.setState({
                error: t("donate.failed", { error: String(e) }),
              })
            )}
        />
      </div>
    </header>
  );
}
