// How the schematic is drawn: colors, grid, wires, crossings, junctions, ports and blocks.
// A style is plain data so it can be saved, exported and shared; presets are complete styles.
import type { CSSProperties } from "react";
import { blockHeight } from "./editor/blockSize";
import type { Crossing } from "./wires";

export const COLOR_KEYS = [
  "bg",
  "grid",
  "fg",
  "muted",
  "panel",
  "border",
  "wire",
  "accent",
  "danger",
  "warn",
  "source",
  "converter",
  "load",
  "passive",
] as const;
export type ColorKey = (typeof COLOR_KEYS)[number];

/** CSS variable each color overrides inside the schematic area. */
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

export const CHOICES = {
  tone: ["inherit", "light", "dark"],
  gridPattern: ["dots", "lines", "cross", "none"],
  dash: ["solid", "dashed", "dotted"],
  corner: ["square", "rounded"],
  crossing: ["none", "hop", "gap"],
  junction: ["dot", "ring", "square", "none"],
  port: ["arrow", "square", "circle", "diamond", "none"],
  portFill: ["solid", "hollow"],
  marker: ["stripe", "outline", "fill", "none"],
  font: ["ui", "mono", "serif"],
} as const;

/** Numeric ranges: [min, max, step]. */
/** One grid step everywhere: the background, snapping, aligning and block sizes. */
export const GRID_STEP = 20;
/** Size of a grid dot or line. */
export const GRID_SIZE = 1;

export const RANGES = {
  gridGap: [8, 80, 2],
  gridSize: [0.5, 4, 0.5],
  wireWidth: [1, 5, 0.5],
  wireRadius: [2, 20, 1],
  hop: [3, 12, 1],
  junctionSize: [4, 14, 1],
  portSize: [6, 16, 1],
  blockRadius: [0, 16, 1],
  blockBorder: [1, 4, 0.5],
} as const;

export type SchematicStyle = {
  /** Light / dark scheme of the area; "inherit" follows the interface theme. */
  tone: (typeof CHOICES.tone)[number];
  /** Colors left out are taken from the interface theme. */
  colors: Partial<Record<ColorKey, string>>;
  grid: {
    show: boolean;
    pattern: (typeof CHOICES.gridPattern)[number];
    gap: number;
    size: number;
    snap: boolean;
  };
  wire: {
    width: number;
    dash: (typeof CHOICES.dash)[number];
    corner: (typeof CHOICES.corner)[number];
    radius: number;
    crossing: Crossing;
    hop: number;
  };
  junction: { shape: (typeof CHOICES.junction)[number]; size: number };
  port: {
    shape: (typeof CHOICES.port)[number];
    size: number;
    fill: (typeof CHOICES.portFill)[number];
  };
  block: {
    radius: number;
    border: number;
    marker: (typeof CHOICES.marker)[number];
    /** Blocks keep the panel color, or are see-through (drawing on paper). */
    transparent: boolean;
    shadow: boolean;
    font: (typeof CHOICES.font)[number];
  };
};

export const DEFAULT_STYLE: SchematicStyle = {
  tone: "inherit",
  colors: {},
  grid: { show: true, pattern: "dots", gap: 20, size: 1, snap: true },
  wire: {
    width: 2,
    dash: "solid",
    corner: "square",
    radius: 8,
    crossing: "none",
    hop: 5,
  },
  junction: { shape: "dot", size: 8 },
  port: { shape: "arrow", size: 10, fill: "solid" },
  block: {
    radius: 8,
    border: 1,
    marker: "stripe",
    transparent: false,
    shadow: true,
    font: "ui",
  },
};

/** Monochrome, as it would print: every kind in the same ink. */
function ink(
  ink: string,
  paper: string,
  gridColor: string,
): SchematicStyle["colors"] {
  return {
    bg: paper,
    grid: gridColor,
    fg: ink,
    muted: ink,
    panel: paper,
    border: ink,
    wire: ink,
    accent: "#1d4ed8",
    danger: "#b91c1c",
    warn: "#92400e",
    source: ink,
    converter: ink,
    load: ink,
    passive: ink,
  };
}

/** Looks, not certified templates: they follow the usual drawing conventions only loosely. */
export const PRESETS: Record<string, SchematicStyle> = {
  default: DEFAULT_STYLE,
  iec: {
    tone: "light",
    colors: ink("#111111", "#ffffff", "#c8c8c8"),
    grid: { show: true, pattern: "dots", gap: 20, size: 1, snap: true },
    wire: {
      width: 1.5,
      dash: "solid",
      corner: "square",
      radius: 8,
      crossing: "none",
      hop: 5,
    },
    junction: { shape: "dot", size: 7 },
    port: { shape: "arrow", size: 8, fill: "hollow" },
    block: {
      radius: 0,
      border: 1.5,
      marker: "none",
      transparent: true,
      shadow: false,
      font: "ui",
    },
  },
  ansi: {
    tone: "light",
    colors: ink("#000000", "#ffffff", "#cfcfcf"),
    grid: { show: true, pattern: "lines", gap: 20, size: 1, snap: true },
    wire: {
      width: 1.5,
      dash: "solid",
      corner: "square",
      radius: 8,
      crossing: "hop",
      hop: 5,
    },
    junction: { shape: "dot", size: 7 },
    port: { shape: "arrow", size: 7, fill: "solid" },
    block: {
      radius: 0,
      border: 1.5,
      marker: "none",
      transparent: true,
      shadow: false,
      font: "ui",
    },
  },
  blueprint: {
    tone: "dark",
    colors: {
      bg: "#0d3b66",
      grid: "#3d6a99",
      fg: "#e8f1ff",
      muted: "#b5cdea",
      panel: "#124a80",
      border: "#6f9bd1",
      wire: "#9be7ff",
      accent: "#ffd166",
      danger: "#ff9a8f",
      warn: "#ffd166",
      source: "#ffd166",
      converter: "#9be7ff",
      load: "#ffb3d1",
      passive: "#c8d6e8",
    },
    grid: { show: true, pattern: "lines", gap: 20, size: 1, snap: true },
    wire: {
      width: 1.5,
      dash: "solid",
      corner: "rounded",
      radius: 8,
      crossing: "gap",
      hop: 5,
    },
    junction: { shape: "ring", size: 8 },
    port: { shape: "arrow", size: 9, fill: "hollow" },
    block: {
      radius: 2,
      border: 1.5,
      marker: "outline",
      transparent: true,
      shadow: false,
      font: "mono",
    },
  },
  paper: {
    tone: "light",
    colors: {
      bg: "#ffffff",
      grid: "#d9d9d9",
      fg: "#111111",
      muted: "#4a4a4a",
      panel: "#ffffff",
      border: "#222222",
      wire: "#111111",
      accent: "#1d4ed8",
      danger: "#b91c1c",
      warn: "#92400e",
      source: "#b45309",
      converter: "#1d4ed8",
      load: "#6d28d9",
      passive: "#444444",
    },
    grid: { show: true, pattern: "cross", gap: 20, size: 1, snap: true },
    wire: {
      width: 2,
      dash: "solid",
      corner: "square",
      radius: 8,
      crossing: "hop",
      hop: 5,
    },
    junction: { shape: "dot", size: 8 },
    port: { shape: "arrow", size: 8, fill: "hollow" },
    block: {
      radius: 2,
      border: 1.5,
      marker: "outline",
      transparent: false,
      shadow: false,
      font: "serif",
    },
  },
  terminal: {
    tone: "dark",
    colors: {
      bg: "#050805",
      grid: "#1c2b1c",
      fg: "#b6f5b6",
      muted: "#7fb77f",
      panel: "#0a120a",
      border: "#2f5f2f",
      wire: "#39ff14",
      accent: "#ffe600",
      danger: "#ff6b6b",
      warn: "#ffb000",
      source: "#ffb000",
      converter: "#39ff14",
      load: "#ff77ff",
      passive: "#7fb77f",
    },
    grid: { show: true, pattern: "dots", gap: 20, size: 1, snap: true },
    wire: {
      width: 2,
      dash: "dashed",
      corner: "square",
      radius: 8,
      crossing: "none",
      hop: 5,
    },
    junction: { shape: "square", size: 8 },
    port: { shape: "arrow", size: 10, fill: "solid" },
    block: {
      radius: 0,
      border: 1,
      marker: "outline",
      transparent: false,
      shadow: false,
      font: "mono",
    },
  },
  graphite: {
    tone: "dark",
    colors: {
      bg: "#1a1a1a",
      grid: "#2f2f2f",
      fg: "#e5e5e5",
      muted: "#a3a3a3",
      panel: "#242424",
      border: "#454545",
      wire: "#fbbf24",
      accent: "#f59e0b",
      danger: "#f87171",
      warn: "#fbbf24",
      source: "#f59e0b",
      converter: "#38bdf8",
      load: "#c084fc",
      passive: "#a3a3a3",
    },
    grid: { show: true, pattern: "dots", gap: 20, size: 1, snap: true },
    wire: {
      width: 2.5,
      dash: "solid",
      corner: "rounded",
      radius: 8,
      crossing: "hop",
      hop: 5,
    },
    junction: { shape: "ring", size: 9 },
    port: { shape: "arrow", size: 10, fill: "solid" },
    block: {
      radius: 8,
      border: 1,
      marker: "fill",
      transparent: false,
      shadow: true,
      font: "ui",
    },
  },
};

const HEX = /^#[0-9a-fA-F]{6}$/;

function pick<T extends string>(
  choices: readonly T[],
  v: unknown,
  fallback: T,
): T {
  return choices.includes(v as T) ? v as T : fallback;
}

function num(
  [lo, hi]: readonly [number, number, number],
  v: unknown,
  fallback: number,
): number {
  return typeof v === "number" && Number.isFinite(v)
    ? Math.min(hi, Math.max(lo, v))
    : fallback;
}

const obj = (v: unknown): Record<string, unknown> =>
  v && typeof v === "object" ? v as Record<string, unknown> : {};

/** Any JSON (a saved or imported style, possibly from an older version) to a valid style. */
export function normalizeStyle(raw: unknown): SchematicStyle {
  const r = obj(raw);
  const d = DEFAULT_STYLE;
  const colors: SchematicStyle["colors"] = {};
  const rc = obj(r.colors);
  for (const k of COLOR_KEYS) {
    const c = rc[k];
    if (typeof c === "string" && HEX.test(c)) colors[k] = c.toLowerCase();
  }
  const g = obj(r.grid);
  const w = obj(r.wire);
  const j = obj(r.junction);
  const p = obj(r.port);
  const b = obj(r.block);
  return {
    tone: pick(CHOICES.tone, r.tone, d.tone),
    colors,
    grid: {
      // A style from before the switch has no `show`: the grid is on then.
      show: g.show !== false,
      pattern: pick(CHOICES.gridPattern, g.pattern, d.grid.pattern),
      gap: GRID_STEP,
      size: GRID_SIZE,
      // Blocks always snap: off the grid, wires get small steps.
      snap: true,
    },
    wire: {
      width: num(RANGES.wireWidth, w.width, d.wire.width),
      dash: pick(CHOICES.dash, w.dash, d.wire.dash),
      corner: pick(CHOICES.corner, w.corner, d.wire.corner),
      radius: num(RANGES.wireRadius, w.radius, d.wire.radius),
      crossing: pick(CHOICES.crossing, w.crossing, d.wire.crossing),
      hop: num(RANGES.hop, w.hop, d.wire.hop),
    },
    junction: {
      shape: pick(CHOICES.junction, j.shape, d.junction.shape),
      size: num(RANGES.junctionSize, j.size, d.junction.size),
    },
    port: {
      shape: pick(CHOICES.port, p.shape, d.port.shape),
      size: num(RANGES.portSize, p.size, d.port.size),
      fill: pick(CHOICES.portFill, p.fill, d.port.fill),
    },
    block: {
      radius: num(RANGES.blockRadius, b.radius, d.block.radius),
      border: num(RANGES.blockBorder, b.border, d.block.border),
      marker: pick(CHOICES.marker, b.marker, d.block.marker),
      transparent: typeof b.transparent === "boolean"
        ? b.transparent
        : d.block.transparent,
      shadow: typeof b.shadow === "boolean" ? b.shadow : d.block.shadow,
      font: pick(CHOICES.font, b.font, d.block.font),
    },
  };
}

export function sameStyle(a: SchematicStyle, b: SchematicStyle): boolean {
  return JSON.stringify(normalizeStyle(a)) ===
    JSON.stringify(normalizeStyle(b));
}

const DASH: Record<SchematicStyle["wire"]["dash"], string> = {
  solid: "none",
  dashed: "7 4",
  dotted: "1.5 4",
};

const FONT: Record<SchematicStyle["block"]["font"], string> = {
  ui: "inherit",
  mono: 'ui-monospace, "SF Mono", Menlo, Consolas, monospace',
  serif: 'Georgia, "Times New Roman", serif',
};

/** CSS custom properties (and color scheme) that restyle everything inside the schematic area. */
export function styleVars(s: SchematicStyle): CSSProperties {
  const vars: Record<string, string> = {
    "--wire-width": String(s.wire.width),
    "--wire-dash": DASH[s.wire.dash],
    "--port-size": `${s.port.size}px`,
    "--block-radius": `${s.block.radius}px`,
    "--block-bw": `${s.block.border}px`,
    // Blocks are as tall as whole grid cells, so that the ports (halfway up) sit on the grid and
    // wires between aligned blocks are straight.
    "--grid-gap": `${s.grid.gap}px`,
    "--block-h": `${blockHeight(s.grid.gap)}px`,
    "--block-font": FONT[s.block.font],
  };
  for (const k of COLOR_KEYS) {
    const c = s.colors[k];
    if (c) vars[COLOR_VAR[k]] = c;
  }
  // Blocks and widgets are drawn in `--block-bg`; a style that sets the panel colour means them.
  // Headers, totals and tracks sit a little off the panel colour, in the style's own ink.
  if (s.colors.panel) {
    vars["--block-bg"] = s.colors.panel;
    vars["--panel-2"] = `color-mix(in srgb, ${s.colors.fg ?? "var(--fg)"} 8%, ${s.colors.panel})`;
  }
  if (s.tone !== "inherit") vars.colorScheme = s.tone;
  return vars as CSSProperties;
}

/** Class names for the options that change structure rather than a number or a color. */
export function styleClasses(s: SchematicStyle): string {
  return [
    `sch-port-${s.port.shape}`,
    `sch-port-${s.port.fill}`,
    `sch-marker-${s.block.marker}`,
    `sch-corner-${s.wire.corner}`,
    s.block.transparent ? "sch-transparent" : "",
    s.block.shadow ? "sch-shadow" : "",
    s.tone === "inherit" ? "" : `tone-${s.tone}`,
  ].filter(Boolean).join(" ");
}

/**
 * Version of the stored style: 2 means the arrow port is the default (it was a square before),
 * 3 means the default block has the design system's radius and raised shadow.
 */
export const STYLE_VERSION = 3;

/**
 * A working copy saved before ports became arrows gets arrows once, whatever style it came from
 * (hidden ports stay hidden). A style saved by the current version is left alone, so a shape
 * chosen on purpose later stays.
 */
export function withArrowPorts(
  style: SchematicStyle,
  version: unknown,
): SchematicStyle {
  if (
    (typeof version === "number" && version >= 2) || style.port.shape === "none"
  ) return style;
  return { ...style, port: { ...style.port, shape: "arrow" } };
}

/**
 * A working copy saved before version 3 that still has the old default block (square-ish corners,
 * no shadow) takes the new default block once. Any other choice of the user stays.
 */
export function withDesignBlock(
  style: SchematicStyle,
  version: unknown,
): SchematicStyle {
  const b = style.block;
  const wasDefault = b.radius === 4 && b.border === 1 && b.marker === "stripe" &&
    !b.transparent && !b.shadow && b.font === "ui";
  if ((typeof version === "number" && version >= 3) || !wasDefault) return style;
  return { ...style, block: { ...b, radius: 8, shadow: true } };
}
