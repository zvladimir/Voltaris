import { useState } from "react";
import { useTranslation } from "react-i18next";
import Icon from "./Icons";
import Library from "./Library";
import { useSidePanels } from "./sidePanels";
import Measure from "./Measure";
import ProjectTree from "./ProjectTreePanel";
import { readText, writeText } from "./localStore";
import { useStore } from "./store";

const TAB_KEY = "voltaris.lefttab.v1";
type Tab = "project" | "library";

function readTab(): Tab {
  return readText(TAB_KEY) === "library" ? "library" : "project";
}

/** The left panel: the project as a tree, or the component library. Folds to a thin rail. */
export default function LeftPanel() {
  const { t } = useTranslation();
  const collapsed = useSidePanels((s) => s.leftCollapsed);
  const set = useSidePanels((s) => s.set);
  const [tab, setTab] = useState<Tab>(readTab);
  const choose = (next: Tab) => {
    setTab(next);
    writeText(TAB_KEY, next);
  };

  if (collapsed) {
    return (
      <aside className="rail library-rail">
        <button
          className="icon-button"
          title={t("layout.showLibrary")}
          aria-label={t("layout.showLibrary")}
          onClick={() => set({ leftCollapsed: false })}
        >
          <Icon name="panelLeft" />
        </button>
        <button
          className="icon-button"
          title={`${t("quickAdd.title")} (Ctrl+K)`}
          aria-label={t("quickAdd.title")}
          onClick={() => useStore.getState().setQuickAdd(true)}
        >
          <Icon name="search" />
        </button>
      </aside>
    );
  }

  return (
    <aside className="left-panel">
      <div className="ltabs" role="tablist">
        {(["project", "library"] as const).map((k) => (
          <button
            key={k}
            role="tab"
            aria-selected={tab === k}
            className={tab === k ? "on" : ""}
            onClick={() => choose(k)}
          >
            {t(`leftpanel.${k}`)}
          </button>
        ))}
        <button
          className="icon-button fold"
          title={t("layout.hideLibrary")}
          aria-label={t("layout.hideLibrary")}
          onClick={() => set({ leftCollapsed: true })}
        >
          <Icon name="panelLeft" />
        </button>
      </div>
      <Measure id={tab === "project" ? "project-tree" : "library"}>
        {tab === "project" ? <ProjectTree /> : <Library />}
      </Measure>
    </aside>
  );
}
