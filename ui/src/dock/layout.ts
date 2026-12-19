// The layout of the work area: the schematic and the analysis panels are tabs of a docking
// layout. The user moves the tabs and splits the area; the layout is remembered on this machine
// (not in the project). This file is plain logic, without React, so that it can be tested.

import { remove } from "../localStore";
import {
  Actions,
  DockLocation,
  type IJsonModel,
  Model,
} from "flexlayout-react";
import type { PanelId } from "../store/types";

const KEY = "voltaris.dock.v1";

/** What a tab shows. `schematic` is the editor, the others are the panels of `PanelId`. */
export type DockTab = "schematic" | PanelId;

/** Tabs every layout has, in the order of the default layout. */
export const BASE_TABS: readonly DockTab[] = [
  "schematic",
  "profiles",
  "timeline",
  "transient",
  "scenarios",
  "sweeps",
  "netlist",
];

/** Panels that are tabs only while the user wants them (they can be closed). */
const OPTIONAL_TABS: readonly DockTab[] = ["problems"];

export const isDockTab = (id: string): id is DockTab =>
  BASE_TABS.includes(id as DockTab) || OPTIONAL_TABS.includes(id as DockTab);

const tab = (id: DockTab) => ({
  type: "tab" as const,
  id,
  name: id,
  component: id,
  enableClose: OPTIONAL_TABS.includes(id),
});

/** One part with all the tabs, the schematic selected. */
export function defaultLayout(): IJsonModel {
  return {
    global: {
      tabSetTabLocation: "bottom",
      tabEnableClose: false,
      tabEnableRename: false,
      tabSetEnableMaximize: false,
      tabSetEnableTabStrip: true,
      tabSetEnableDeleteWhenEmpty: true,
      tabSetMinWidth: 120,
      tabSetMinHeight: 120,
      enableEdgeDock: true,
    },
    layout: {
      type: "row",
      children: [{
        type: "tabset",
        id: "main",
        weight: 100,
        selected: 0,
        children: BASE_TABS.map(tab),
      }],
    },
  };
}

/** The ids of all tabs in a model. */
export function tabIds(model: Model): string[] {
  const ids: string[] = [];
  model.visitNodes((node) => {
    if (node.getType() === "tab") ids.push(node.getId());
  });
  return ids;
}

/** A saved layout is used only when it has every base tab exactly once and no stranger. */
export function validLayout(model: Model): boolean {
  const ids = tabIds(model);
  return BASE_TABS.every((t) => ids.filter((i) => i === t).length === 1) &&
    ids.every(isDockTab) && new Set(ids).size === ids.length;
}

export function loadLayout(
  storage: Pick<Storage, "getItem"> | null = safeStorage(),
): Model {
  try {
    const text = storage?.getItem(KEY);
    if (text) {
      const model = Model.fromJson(JSON.parse(text) as IJsonModel);
      if (validLayout(model)) return model;
    }
  } catch {
    // corrupt or unavailable: fall back to the default
  }
  return Model.fromJson(defaultLayout());
}

export function saveLayout(
  model: Model,
  storage: Pick<Storage, "setItem"> | null = safeStorage(),
): void {
  try {
    storage?.setItem(KEY, JSON.stringify(model.toJson()));
  } catch {
    // not remembered; the layout still works for this session
  }
}

function safeStorage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

/**
 * Shows a panel: selects its tab, or opens the tab next to the schematic when it was closed.
 * Returns false for a tab that does not exist and cannot be made.
 */
export function revealTab(model: Model, id: DockTab): boolean {
  if (model.getNodeById(id)) {
    model.doAction(Actions.selectTab(id));
    return true;
  }
  if (!OPTIONAL_TABS.includes(id)) return false;
  const home = model.getNodeById("schematic")?.getParent() ??
    model.getActiveTabset();
  if (!home) return false;
  model.doAction(
    Actions.addTab(tab(id), home.getId(), DockLocation.CENTER, -1, true),
  );
  return true;
}

/** The window event that asks the dock to put its layout back (see `Dock`). */
export const RESET_DOCK_EVENT = "voltaris:reset-dock";

/** Puts the layout of the work area back as it was at the start. */
export function resetDockLayout(): void {
  remove(KEY);
  window.dispatchEvent(new Event(RESET_DOCK_EVENT));
}
