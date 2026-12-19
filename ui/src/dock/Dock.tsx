import "flexlayout-react/style/light.css";
import { lazy, type ReactNode, Suspense, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import {
  Actions,
  DockLocation,
  type ITabRenderValues,
  type ITabSetRenderValues,
  Layout,
  Model,
  type TabNode,
  type TabSetNode,
} from "flexlayout-react";
import Diagnostics from "../Diagnostics";
import Editor from "../Editor";
import Icon from "../Icons";
import Measure from "../Measure";
import { useStore } from "../store";
import {
  defaultLayout,
  type DockTab,
  isDockTab,
  loadLayout,
  RESET_DOCK_EVENT,
  revealTab,
  saveLayout,
} from "./layout";

// The analysis panels load when first shown; the app starts without them.
const NetlistPanel = lazy(() => import("../NetlistPanel"));
const ProfilesPanel = lazy(() => import("../ProfilesPanel"));
const ScenarioPanel = lazy(() => import("../ScenarioPanel"));
const SweepPanel = lazy(() => import("../SweepPanel"));
const TimelinePanel = lazy(() => import("../TimelinePanel"));
const TransientPanel = lazy(() => import("../TransientPanel"));

type IconName = Parameters<typeof Icon>[0]["name"];

const TAB_ICON: Record<DockTab, IconName> = {
  schematic: "doc",
  profiles: "profiles",
  timeline: "timeline",
  transient: "transient",
  scenarios: "scenarios",
  sweeps: "sweeps",
  netlist: "spice",
  problems: "warning",
};

/** The i18n key of the name of a tab. */
const TAB_NAME: Record<DockTab, string> = {
  schematic: "dock.schematic",
  profiles: "profile.toggle",
  timeline: "timeline.toggle",
  transient: "transient.toggle",
  scenarios: "scenario.toggle",
  sweeps: "sweep.toggle",
  netlist: "netlist.toggle",
  problems: "diag.title",
};

function TabBody({ id }: { id: DockTab }) {
  const { t } = useTranslation();
  switch (id) {
    case "schematic":
      return (
        <Measure id="editor">
          <Editor />
        </Measure>
      );
    case "profiles":
      return <ProfilesPanel />;
    case "timeline":
      return <TimelinePanel />;
    case "transient":
      return <TransientPanel />;
    case "scenarios":
      return <ScenarioPanel />;
    case "sweeps":
      return <SweepPanel />;
    case "netlist":
      return <NetlistPanel />;
    case "problems":
      return (
        <section className="tab-panel problems-panel">
          <Diagnostics emptyHint={t("diag.none")} />
        </section>
      );
  }
}

/** The menu of a part: split it, or put the whole layout back as it was. */
function PartMenu({
  model,
  part,
  onReset,
}: {
  model: Model;
  part: TabSetNode;
  onReset: () => void;
}) {
  const { t } = useTranslation();
  const [at, setAt] = useState<DOMRect | null>(null);
  const close = () => setAt(null);
  const selected = part.getSelectedNode();
  const canSplit = part.getChildren().length > 1 && selected !== undefined;
  const split = (where: DockLocation) => {
    if (selected) {
      model.doAction(
        Actions.moveNode(selected.getId(), part.getId(), where, -1),
      );
    }
  };
  useEffect(() => {
    if (!at) return;
    window.addEventListener("pointerdown", close, { once: true });
    return () => window.removeEventListener("pointerdown", close);
  }, [at]);

  const item = (label: string, run: () => void, off = false) => (
    <button
      role="menuitem"
      className=""
      disabled={off}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={() => {
        close();
        run();
      }}
    >
      {label}
    </button>
  );

  return (
    <>
      <button
        className="dock-menu-button"
        title={t("dock.menu")}
        aria-label={t("dock.menu")}
        aria-haspopup="menu"
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) =>
          setAt(at ? null : e.currentTarget.getBoundingClientRect())}
      >
        <Icon name="dots" />
      </button>
      {at && createPortal(
        <div
          role="menu"
          className="dock-menu"
          style={{
            left: Math.max(8, at.right - 220),
            bottom: window.innerHeight - at.top + 4,
          }}
        >
          {item(
            t("dock.splitRight"),
            () => split(DockLocation.RIGHT),
            !canSplit,
          )}
          {item(
            t("dock.splitDown"),
            () => split(DockLocation.BOTTOM),
            !canSplit,
          )}
          {item(t("dock.reset"), onReset)}
        </div>,
        document.body,
      )}
    </>
  );
}

/**
 * The work area: the schematic and the analysis panels are tabs with their names at the bottom.
 * Tabs are dragged to the edge of a part (the area splits), into its middle (a tab of that part)
 * or onto a tab strip (the order changes); the bars between parts resize them. The layout is
 * remembered on this machine.
 */
export default function Dock() {
  const { t } = useTranslation();
  const [model, setModel] = useState(() => loadLayout());
  const request = useStore((s) => s.panelRequest);

  useEffect(() => {
    if (request && isDockTab(request.panel)) revealTab(model, request.panel);
  }, [request, model]);

  const reset = () => {
    const fresh = Model.fromJson(defaultLayout());
    saveLayout(fresh);
    setModel(fresh);
  };

  // "Reset layout" in the settings
  useEffect(() => {
    window.addEventListener(RESET_DOCK_EVENT, reset);
    return () => window.removeEventListener(RESET_DOCK_EVENT, reset);
  }, []);

  const factory = (node: TabNode): ReactNode => {
    const id = node.getComponent() ?? "";
    if (!isDockTab(id)) return null;
    return (
      <div
        className={`dock-tab ${
          id === "schematic" ? "dock-schematic" : "dock-panel"
        }`}
      >
        <Suspense fallback={null}>
          <TabBody id={id} />
        </Suspense>
      </div>
    );
  };

  const onRenderTab = (node: TabNode, values: ITabRenderValues) => {
    const id = node.getComponent() ?? "";
    if (!isDockTab(id)) return;
    values.leading = <Icon name={TAB_ICON[id]} />;
    values.content = <span>{t(TAB_NAME[id])}</span>;
  };

  const onRenderTabSet = (
    node: TabSetNode | { getType(): string },
    values: ITabSetRenderValues,
  ) => {
    if (node.getType() !== "tabset") return;
    values.buttons.push(
      <PartMenu
        key="menu"
        model={model}
        part={node as TabSetNode}
        onReset={reset}
      />,
    );
  };

  return (
    <div className="dock">
      <Layout
        model={model}
        factory={factory}
        onRenderTab={onRenderTab}
        onRenderTabSet={onRenderTabSet}
        onModelChange={(m) => saveLayout(m)}
        realtimeResize
      />
    </div>
  );
}
