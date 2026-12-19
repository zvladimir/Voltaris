// Size of a cable or bus bar: friendly units for typing (mm, mm², m) over the SI numbers that the
// core stores, and the choices offered in the inspector. The resistance itself is computed by the
// core (`Geometry::resistance`) and arrives as the block's `resistance` parameter.
import type { CrossSection, Geometry, Material } from "./ipc";

export const SHAPES: CrossSection[] = ["Round", "Rect", "Area"];
export const MATERIALS: Material[] = [
  "Copper",
  "Aluminium",
  "Silver",
  "Gold",
  "Brass",
  "Steel",
  "Nickel",
  "Tin",
  "Custom",
];

/** What a new cable gets: 1 m of round copper wire, 1.6 mm in diameter. Same as the core's. */
export function defaultGeometry(): Geometry {
  return {
    shape: "Round",
    diameter: 1.6e-3,
    width: 20e-3,
    thickness: 3e-3,
    area: 2.0e-6,
    length: 1.0,
    material: "Copper",
    resistivity: 1.724e-8,
    temp_coeff: 0.00393,
    temperature: 20.0,
  };
}

/** A unit a field accepts, and how many SI units it is. */
type Units = { default: string; scale: Record<string, number> };

export const MM: Units = {
  default: "mm",
  scale: { um: 1e-6, "µm": 1e-6, mm: 1e-3, cm: 1e-2, m: 1 },
};
export const METRES: Units = {
  default: "m",
  scale: { mm: 1e-3, cm: 1e-2, m: 1, km: 1e3 },
};
export const MM2: Units = {
  default: "mm²",
  scale: {
    "mm2": 1e-6,
    "mm²": 1e-6,
    "cm2": 1e-4,
    "cm²": 1e-4,
    "m2": 1,
    "m²": 1,
  },
};
/** Ω·mm²/m is the usual unit of resistivity of conductors (copper: 0.0172); 1 Ω·mm²/m = 1e-6 Ω·m. */
export const OHM_MM2_PER_M: Units = {
  default: "Ω·mm²/m",
  scale: { "Ω·mm²/m": 1e-6, "Ωmm²/m": 1e-6, "Ω·m": 1, "Ωm": 1 },
};

const NUMBER =
  /^\s*([+-]?(?:\d+[.,]?\d*|[.,]\d+)(?:e[+-]?\d+)?)\s*([^\d\s].*?)?\s*$/i;

/** "1.6", "1.6 mm", "0.0016 m" → metres; a bare number means the field's own unit. */
export function parseSized(text: string, units: Units): number | null {
  const m = NUMBER.exec(text);
  if (!m) return null;
  const value = Number(m[1].replace(",", "."));
  const unit = m[2] === undefined ? units.default : m[2];
  const scale = units.scale[unit];
  if (scale === undefined || !Number.isFinite(value)) return null;
  // 2.5 * 1e-6 is 2.4999999999999998e-6: keep what was typed
  return Number((value * scale).toPrecision(12));
}

/** The SI value as it is shown in the field, in the field's own unit, without float noise. */
export function showSized(value: number, units: Units): string {
  const scale = units.scale[units.default];
  return String(Number((value / scale).toPrecision(8)));
}

/** Cross-section area in m², as the core computes it. */
export function crossSection(g: Geometry): number {
  // Numbers the core could not write (NaN) arrive as null.
  switch (g.shape) {
    case "Round":
      return Math.PI * ((g.diameter ?? NaN) / 2) ** 2;
    case "Rect":
      return (g.width ?? NaN) * (g.thickness ?? NaN);
    case "Area":
      return g.area ?? NaN;
  }
}

export const CELSIUS: Units = {
  default: "°C",
  scale: { "°C": 1, C: 1 },
};
