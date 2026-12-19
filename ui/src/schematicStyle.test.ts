import { assert, assertEquals } from "jsr:@std/assert@1";
import {
  DEFAULT_STYLE,
  normalizeStyle,
  PRESETS,
  sameStyle,
  styleClasses,
  STYLE_VERSION,
  styleVars,
  withArrowPorts,
  withDesignBlock,
} from "./schematicStyle.ts";

Deno.test("every preset is already valid", () => {
  for (const [id, style] of Object.entries(PRESETS)) {
    assert(sameStyle(style, normalizeStyle(style)), id);
  }
});

Deno.test("normalizing repairs junk and clamps numbers", () => {
  const s = normalizeStyle({
    tone: "purple",
    colors: { wire: "#ABCDEF", bg: "red", fg: "url(x)" },
    wire: { width: 99, crossing: "hop", dash: 3 },
    port: { shape: "diamond", size: "big" },
  });
  assertEquals(s.tone, "inherit");
  assertEquals(s.colors, { wire: "#abcdef" });
  assertEquals(s.wire.width, 5);
  assertEquals(s.wire.crossing, "hop");
  assertEquals(s.wire.dash, "solid");
  assertEquals(s.port.shape, "diamond");
  assertEquals(s.port.size, DEFAULT_STYLE.port.size);
});

Deno.test("normalizing nonsense gives the default", () => {
  for (const raw of [null, 5, "x", [], undefined]) {
    assert(sameStyle(normalizeStyle(raw), DEFAULT_STYLE));
  }
});

Deno.test("the grid is shown unless it was turned off", () => {
  assert(DEFAULT_STYLE.grid.show);
  assert(normalizeStyle({ grid: {} }).grid.show);
  assert(!normalizeStyle({ grid: { show: false } }).grid.show);
});

Deno.test("only chosen colors become CSS variables", () => {
  const vars = styleVars({
    ...DEFAULT_STYLE,
    tone: "dark",
    colors: { wire: "#112233" },
  }) as Record<string, string>;
  assertEquals(vars["--wire"], "#112233");
  assertEquals(vars["--bg"], undefined);
  assertEquals(vars.colorScheme, "dark");
  assert(styleClasses(DEFAULT_STYLE).includes("sch-marker-stripe"));
});

Deno.test("a working copy from before the arrows gets arrow ports once", () => {
  const circle = { ...PRESETS.graphite, port: { ...PRESETS.graphite.port, shape: "circle" as const } };
  assertEquals(withArrowPorts(circle, undefined).port.shape, "arrow");
  // saved by the current version: a shape chosen on purpose stays
  assertEquals(withArrowPorts(circle, STYLE_VERSION).port.shape, "circle");
  // hidden ports stay hidden
  const hidden = { ...circle, port: { ...circle.port, shape: "none" as const } };
  assertEquals(withArrowPorts(hidden, undefined).port.shape, "none");
});

Deno.test("every built-in style has arrow ports", () => {
  for (const [id, style] of Object.entries(PRESETS)) assertEquals(style.port.shape, "arrow", id);
});

Deno.test("a saved copy with the old default block takes the new one once", () => {
  const old = { ...DEFAULT_STYLE, block: { ...DEFAULT_STYLE.block, radius: 4, shadow: false } };
  const upgraded = withDesignBlock(old, 2);
  assertEquals([upgraded.block.radius, upgraded.block.shadow], [8, true]);
  // already saved by this version: left alone, even if it looks like the old default
  assertEquals(withDesignBlock(old, STYLE_VERSION).block.radius, 4);
  // an own choice is never overwritten
  const own = { ...old, block: { ...old.block, radius: 2 } };
  assertEquals(withDesignBlock(own, 2).block.radius, 2);
  assertEquals(withArrowPorts({ ...DEFAULT_STYLE, port: { ...DEFAULT_STYLE.port, shape: "circle" } }, 2).port.shape, "circle");
});

Deno.test("the style's panel colour also colours the blocks, its background the canvas", () => {
  const vars = styleVars({ ...DEFAULT_STYLE, colors: { bg: "#112233", panel: "#445566" } }) as Record<string, string>;
  assertEquals(vars["--canvas"], "#112233");
  assertEquals(vars["--block-bg"], "#445566");
  assert(vars["--panel-2"].includes("#445566"));
});

Deno.test("a fixed light or dark surface is a class of its own, the default is none", () => {
  assert(!styleClasses(DEFAULT_STYLE).includes("tone-"));
  assert(styleClasses({ ...DEFAULT_STYLE, tone: "dark" }).includes("tone-dark"));
  assert(styleClasses({ ...DEFAULT_STYLE, tone: "light" }).includes("tone-light"));
});
