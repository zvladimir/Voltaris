// Per-machine preferences, remembered between sessions (not stored in the project).
import i18n from "./i18n";
import { savedLanguage, SETTINGS_KEY as KEY, type Language } from "./language";
import { readJson, writeJson } from "./localStore";
import { create } from "zustand";
import type { EngineKind } from "./bindings";
import {
  normalizeStyle,
  PRESETS,
  type SchematicStyle,
  STYLE_VERSION,
  withArrowPorts,
  withDesignBlock,
} from "./schematicStyle";

/** Dark / light tone of each fixed UI theme; "system" follows the OS. */
export const THEME_TONE = {
  light: "light",
  dark: "dark",
  midnight: "dark",
  nord: "dark",
  sepia: "light",
  contrast: "dark",
} as const;
export type Theme = "system" | keyof typeof THEME_TONE;

/** The colours a theme card shows (the same as in the CSS tokens). */
export const THEME_PREVIEW: Record<
  keyof typeof THEME_TONE,
  { canvas: string; panel: string; accent: string; border: string }
> = {
  light: { canvas: "#f6f5f1", panel: "#e8e6e0", accent: "#2c5bc4", border: "#c9c5ba" },
  dark: { canvas: "#101216", panel: "#1d2026", accent: "#6ea0ff", border: "#3a3f47" },
  midnight: { canvas: "#080c18", panel: "#121a30", accent: "#7aa2ff", border: "#2c3a63" },
  nord: { canvas: "#2a2f3a", panel: "#3b4252", accent: "#88c0d0", border: "#4c566a" },
  sepia: { canvas: "#fffaf0", panel: "#f1e8d4", accent: "#b45309", border: "#cdbf9f" },
  contrast: { canvas: "#000000", panel: "#0a0a0a", accent: "#ffd400", border: "#9a9a9a" },
};
export const THEMES = ["system", ...Object.keys(THEME_TONE)] as Theme[];

type Persisted = {
  /** Language of the interface, the tips and the help. */
  language: Language;
  theme: Theme;
  /** Id of the preset or saved style the working copy started from. */
  schematicBase: string;
  /** The working copy that is drawn; edits change this, not the preset. */
  schematic: SchematicStyle;
  userStyles: Record<string, SchematicStyle>;
  /** Who calculates. */
  engine: EngineKind;
  /** The small overview map in the corner of the schematic (it can hide part of the scheme). */
  showMinimap: boolean;
};

// the first version stored only a theme name for the schematic
const LEGACY_SCHEMATIC = ["blueprint", "paper", "terminal", "graphite"];

function load(): Persisted {
  const base: Persisted = {
    language: "en",
    theme: "system",
    schematicBase: "default",
    schematic: PRESETS.default,
    userStyles: {},
    engine: "Voltaris",
    showMinimap: true,
  };
  {
    const saved = readJson(KEY) as Record<string, unknown> | null;
    if (saved && typeof saved === "object") {
      const userStyles: Persisted["userStyles"] = {};
      const raw = saved.userStyles;
      if (raw && typeof raw === "object") {
        for (const [name, v] of Object.entries(raw)) {
          userStyles[name] = normalizeStyle(v);
        }
      }
      const legacy = LEGACY_SCHEMATIC.includes(saved.schematicTheme as string)
        ? saved.schematicTheme as string
        : null;
      const schematicBase = typeof saved.schematicBase === "string"
        ? saved.schematicBase
        : legacy ?? base.schematicBase;
      const theme = THEMES.includes(saved.theme as Theme)
        ? saved.theme as Theme
        : base.theme;
      const schematic = saved.schematic
        ? withDesignBlock(
          withArrowPorts(normalizeStyle(saved.schematic), saved.styleVersion),
          saved.styleVersion,
        )
        : PRESETS[schematicBase] ?? base.schematic;
      // A built-in style of the other tone than the window (saved before it was reset on a theme
      // change) shows a dark canvas in a light window: use the default style.
      const clash = clashes(schematicBase, theme);
      return {
        language: savedLanguage(saved.language),
        theme,
        schematicBase: clash ? "default" : schematicBase,
        schematic: clash ? PRESETS.default : schematic,
        userStyles,
        engine: saved.engine === "Ngspice" ? "Ngspice" : base.engine,
        showMinimap: saved.showMinimap !== false,
      };
    }
  }
  return base;
}

/** A built-in style whose tone is the other one than the window's. */
function clashes(base: string, theme: Theme): boolean {
  const tone = PRESETS[base]?.tone;
  return (tone === "light" || tone === "dark") && (tone === "dark") !== uiIsDark(theme);
}

/** Whether the UI is dark right now (resolves "system" through the OS preference). */
export function uiIsDark(theme: Theme): boolean {
  if (theme === "system") {
    return typeof window !== "undefined" &&
      window.matchMedia("(prefers-color-scheme: dark)").matches;
  }
  return THEME_TONE[theme] === "dark";
}

/** Tone of the schematic area: its own style decides, "inherit" follows the interface. */
export function schematicIsDark(
  s: { theme: Theme; schematic: SchematicStyle },
): boolean {
  return s.schematic.tone === "inherit"
    ? uiIsDark(s.theme)
    : s.schematic.tone === "dark";
}

/** "system" leaves the attribute off so the prefers-color-scheme rules apply. */
function applyTheme(theme: Theme) {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

/** A saved style or a preset by id. */
export function styleById(
  id: string,
  userStyles: Record<string, SchematicStyle>,
): SchematicStyle | null {
  return userStyles[id] ?? PRESETS[id] ?? null;
}

type Store = Persisted & {
  open: boolean;
  setOpen: (open: boolean) => void;
  /** Switch the interface language now and remember it. */
  setLanguage: (language: Language) => void;
  setTheme: (theme: Theme) => void;
  /** Only remembers the choice; `store.setEngine` also tells the core. */
  setEngineChoice: (engine: EngineKind) => void;
  setShowMinimap: (show: boolean) => void;
  /** Start a working copy from a preset or a saved style. */
  chooseSchematic: (id: string) => void;
  /** Change the working copy. */
  editSchematic: (edit: (s: SchematicStyle) => SchematicStyle) => void;
  /** Store the working copy under a name (new, or replacing a saved style). */
  saveSchematic: (name: string) => void;
  deleteSchematic: (name: string) => void;
};

export const useSettings = create<Store>((set, get) => {
  const persist = (patch: Partial<Persisted>) => {
    set(patch);
    const { language, theme, schematicBase, schematic, userStyles, engine, showMinimap } = get();
    writeJson(KEY, {
      language,
      theme,
      schematicBase,
      schematic,
      userStyles,
      engine,
      showMinimap,
      styleVersion: STYLE_VERSION,
    });
  };
  return {
    ...load(),
    open: false,
    setOpen: (open) => set({ open }),
    setLanguage: (language) => {
      document.documentElement.lang = language;
      void i18n.changeLanguage(language);
      persist({ language });
    },
    setTheme: (theme) => {
      applyTheme(theme);
      // A built-in style of the other tone would leave a dark canvas in a light window (or the
      // reverse): such a style gives way to the default one, which follows the theme.
      const { schematicBase } = get();
      const clash = clashes(schematicBase, theme);
      if (clash) persist({ theme, schematicBase: "default", schematic: PRESETS.default });
      else persist({ theme });
    },
    setEngineChoice: (engine) => persist({ engine }),
    setShowMinimap: (showMinimap) => persist({ showMinimap }),
    chooseSchematic: (id) => {
      const style = styleById(id, get().userStyles);
      if (style) persist({ schematicBase: id, schematic: style });
    },
    editSchematic: (edit) =>
      persist({ schematic: normalizeStyle(edit(get().schematic)) }),
    saveSchematic: (name) => {
      const clean = name.trim();
      if (!clean || clean in PRESETS) return;
      persist({
        schematicBase: clean,
        userStyles: { ...get().userStyles, [clean]: get().schematic },
      });
    },
    deleteSchematic: (name) => {
      const { [name]: _gone, ...rest } = get().userStyles;
      persist({
        userStyles: rest,
        schematicBase: get().schematicBase === name
          ? "default"
          : get().schematicBase,
      });
    },
  };
});

applyTheme(useSettings.getState().theme);
