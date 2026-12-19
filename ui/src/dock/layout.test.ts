import { assert, assertEquals } from "jsr:@std/assert@1";
import { Actions, DockLocation, Model } from "flexlayout-react";
import {
  BASE_TABS,
  defaultLayout,
  loadLayout,
  revealTab,
  saveLayout,
  tabIds,
  validLayout,
} from "./layout.ts";

/** How many parts the area is divided into. */
const parts = (model: Model) => {
  let n = 0;
  model.visitNodes((node) => {
    if (node.getType() === "tabset") n += 1;
  });
  return n;
};

/** A storage in memory. */
function memory(initial?: string) {
  let value = initial ?? null;
  return {
    getItem: () => value,
    setItem: (_k: string, v: string) => {
      value = v;
    },
    get value() {
      return value;
    },
  };
}

Deno.test("the default layout is one part with every tab, names at the bottom", () => {
  const model = Model.fromJson(defaultLayout());
  assertEquals(tabIds(model), [...BASE_TABS]);
  assert(validLayout(model));
  assertEquals(
    model.getNodeById("main")?.getChildren().length,
    BASE_TABS.length,
  );
  assertEquals(defaultLayout().global?.tabSetTabLocation, "bottom");
});

Deno.test("a saved layout is used; a corrupt or incomplete one is not", () => {
  const split = Model.fromJson(defaultLayout());
  split.doAction(Actions.moveNode("timeline", "main", DockLocation.RIGHT, -1));
  const storage = memory();
  saveLayout(split, storage);
  assertEquals(tabIds(loadLayout(storage)).sort(), [...BASE_TABS].sort());
  assertEquals(parts(loadLayout(storage)), 2);

  assertEquals(parts(loadLayout(memory("not json"))), 1);

  const missing = Model.fromJson(defaultLayout());
  missing.doAction(Actions.deleteTab("sweeps"));
  const incomplete = memory(JSON.stringify(missing.toJson()));
  assert(tabIds(loadLayout(incomplete)).includes("sweeps"));
  assertEquals(parts(loadLayout(incomplete)), 1);

  assertEquals(tabIds(loadLayout(null)).length, BASE_TABS.length);
});

Deno.test("splitting by moving a tab to the edge gives two parts", () => {
  const model = Model.fromJson(defaultLayout());
  model.doAction(
    Actions.moveNode("scenarios", "main", DockLocation.BOTTOM, -1),
  );
  assertEquals(parts(model), 2);
  assert(validLayout(model));
});

Deno.test("showing Problems opens its tab once, next to the schematic, and selects it", () => {
  const model = Model.fromJson(defaultLayout());
  assert(revealTab(model, "problems"));
  assertEquals(tabIds(model).filter((i) => i === "problems").length, 1);
  assertEquals(model.getNodeById("problems")?.getParent()?.getId(), "main");
  assert(revealTab(model, "problems"));
  assertEquals(tabIds(model).filter((i) => i === "problems").length, 1);
  assert(validLayout(model));
});

Deno.test("showing an existing panel selects its tab", () => {
  const model = Model.fromJson(defaultLayout());
  assert(revealTab(model, "sweeps"));
  const part = model.getNodeById("main");
  // deno-lint-ignore no-explicit-any
  assertEquals((part as any).getSelectedNode().getId(), "sweeps");
});
