import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import Dock from "./dock/Dock";
import Icon from "./Icons";
import Inspector from "./Inspector";
import { onMcpConnection } from "./ipc";
import { startDocSync } from "./store/docSync";
import { useMcp } from "./mcpStore";
import { clamp, LIMITS, useSidePanels } from "./sidePanels";
import LeftPanel from "./LeftPanel";
import Measure from "./Measure";
import QuickAdd from "./QuickAdd";
import Splitter from "./Splitter";
import StatusBar from "./StatusBar";
import BugReport from "./BugReportDialog";
import { openBugReport } from "./bugReport";
import { installCloseGuard } from "./closeGuard";
import ExportDialog from "./ExportDialog";
import { openHelpWindow } from "./helpWindow";
import SettingsDialog from "./SettingsDialog";
import TopBar from "./TopBar";
import { isTyping, shortcutFor, type ShortcutId } from "./shortcuts";
import { useStore } from "./store";

/**
 * Recalculates (debounced) whenever there is no result for the current model. A component of its
 * own, so that every new state re-renders only this and not the whole app.
 */
function AutoCalc() {
  const doc = useStore((s) => s.doc);
  const auto = useStore((s) => s.auto);
  const calculating = useStore((s) => s.calculating);
  const { calculate } = useStore.getState();
  const needsCalc = doc !== null && (doc.result === null || doc.result_stale);
  useEffect(() => {
    if (!auto || !needsCalc || calculating) return;
    const timer = setTimeout(() => void calculate(), 250);
    return () => clearTimeout(timer);
  }, [auto, needsCalc, calculating, doc, calculate]);
  return null;
}

export default function App() {
  const { t } = useTranslation();
  const panels = useSidePanels();
  const { init } = useStore.getState();

  useEffect(() => {
    void init();
  }, [init]);

  // Closing the window with unsaved changes asks first.
  useEffect(() => {
    let release: (() => void) | null = null;
    let disposed = false;
    void installCloseGuard(() => useStore.getState().confirmDiscard())
      .then((fn) => (disposed ? fn() : (release = fn)))
      .catch(() => undefined); // not in a Tauri window (tests, a browser)
    return () => {
      disposed = true;
      release?.();
    };
  }, []);

  // Sweep progress and edits of an agent arrive as events (see store/docSync.ts).
  useEffect(
    () =>
      startDocSync({
        refreshRuns: () => void useStore.getState().refreshRuns(),
        reload: () => void useStore.getState().reload(),
      }),
    [],
  );

  // The connection of an agent to the MCP server.
  useEffect(() => {
    let unlistenConnection: (() => void) | null = null;
    let disposed = false;
    void onMcpConnection((connected) => useMcp.getState().setConnected(connected))
      .then((fn) => (disposed ? fn() : (unlistenConnection = fn)));
    void useMcp.getState().load().catch(() => undefined);
    return () => {
      disposed = true;
      unlistenConnection?.();
    };
  }, []);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      const id = shortcutFor(e, isTyping(e.target));
      if (id === null) return;
      const store = useStore.getState();
      const panels = useSidePanels.getState();
      const run: Record<ShortcutId, () => unknown> = {
        calculate: () => store.calculate(),
        help: () =>
          openHelpWindow().catch((e) => useStore.setState({ error: String(e) })),
        delete: () => store.deleteSelection(),
        quickAdd: () => store.setQuickAdd(!store.quickAddOpen),
        bugReport: () => openBugReport(),
        toggleRight: () => panels.set({ rightCollapsed: !panels.rightCollapsed }),
        toggleLeft: () => panels.set({ leftCollapsed: !panels.leftCollapsed }),
        selectAll: () => store.canvas?.selectAll(),
        undo: () => store.undo(),
        redo: () => store.redo(),
        copy: () => store.copySelection(),
        cut: () => store.cutSelection(),
        paste: () => store.paste(),
        duplicate: () => store.duplicateSelection(),
        cloneGroup: () => store.cloneGroup(),
        group: () => store.groupSelection(),
        ungroup: () => store.ungroup(),
        save: () => store.saveProject(false),
        saveAs: () => store.saveProject(true),
        open: () => store.openProject(),
        new: () => store.newProject(),
      };
      void run[id]();
      e.preventDefault();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="app">
      <AutoCalc />
      <TopBar />
      <main className="workspace">
        <div
          className="side"
          style={panels.leftCollapsed
            ? undefined
            : { width: panels.libraryWidth }}
        >
          <LeftPanel />
        </div>
        {!panels.leftCollapsed && (
          <Splitter
            orientation="vertical"
            label={t("layout.resizeLibrary")}
            getSize={() => useSidePanels.getState().libraryWidth}
            onResize={(w) =>
              panels.set({ libraryWidth: clamp(w, LIMITS.library) })}
            onReset={() => panels.set({ libraryWidth: 272 })}
          />
        )}
        <div className="canvas">
          <Dock />
        </div>
        {!panels.rightCollapsed && (
          <Splitter
            orientation="vertical"
            invert
            label={t("layout.resizeInspector")}
            getSize={() => useSidePanels.getState().inspectorWidth}
            onResize={(w) =>
              panels.set({ inspectorWidth: clamp(w, LIMITS.inspector) })}
            onReset={() => panels.set({ inspectorWidth: 336 })}
          />
        )}
        <div
          className="side"
          style={panels.rightCollapsed
            ? undefined
            : { width: panels.inspectorWidth }}
        >
          {panels.rightCollapsed
            ? (
              <aside className="rail inspector-rail">
                <button
                  className="icon-button"
                  title={`${t("layout.showInspector")} (Ctrl+Alt+B)`}
                  aria-label={t("layout.showInspector")}
                  onClick={() => panels.set({ rightCollapsed: false })}
                >
                  <Icon name="panelRight" />
                </button>
              </aside>
            )
            : (
              <Measure id="inspector">
                <Inspector />
              </Measure>
            )}
        </div>
      </main>
      <Measure id="statusbar">
        <StatusBar />
      </Measure>
      <QuickAdd />
      <SettingsDialog />
      <ExportDialog />
      <BugReport />
    </div>
  );
}
