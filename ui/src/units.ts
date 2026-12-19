const PREFIXES: Record<string, number> = {
  p: 1e-12,
  n: 1e-9,
  u: 1e-6,
  µ: 1e-6,
  m: 1e-3,
  "": 1,
  k: 1e3,
  M: 1e6,
  G: 1e9,
};

const PATTERN =
  /^\s*([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)\s*([pnuµmkMG]?)\s*([A-Za-zΩ%]*)\s*$/;

/**
 * A unit as a field shows it: the text ("µF"), the base unit ("F"), the prefix shown by default
 * ("µ") and its scale (1e-6).
 */
function splitUnit(unit: string): {
  base: string;
  prefix: string;
  scale: number;
} {
  const prefix = unit.length > 1 && PREFIXES[unit[0]] !== undefined ? unit[0] : "";
  return {
    base: unit.slice(prefix.length),
    prefix,
    scale: PREFIXES[prefix] ?? 1,
  };
}

/**
 * Parses a value typed by the user ("3.3", "500m", "3.3V", "10 mA", "90%") into SI.
 * `unit` is the unit the field shows ("F", "µF", …): a number without a prefix or suffix is in
 * that unit, and any prefix of the same base unit is accepted ("100nF" in a µF field).
 * Returns null when the text is not a valid value.
 */
export function parseQuantity(text: string, unit: string): number | null {
  const m = PATTERN.exec(text);
  if (!m) return null;
  const [, num, prefix, suffix] = m;
  const field = splitUnit(unit);
  let scale = PREFIXES[prefix];
  if (suffix === "%") {
    scale *= 0.01;
  } else if (suffix !== "" && suffix !== field.base) {
    return null;
  }
  // Nothing typed after the number: it is in the unit the field shows.
  if (prefix === "" && suffix === "") scale = field.scale;
  const value = Number(num) * scale;
  return Number.isFinite(value) ? value : null;
}

/** Formats an SI value for an input field, without float noise (0.30000000000000004 → "0.3"). */
export function formatQuantity(value: number | null): string {
  if (value === null) return "";
  return String(Number(value.toPrecision(12)));
}

/** Formats an SI value in the unit the field shows (1e-5 F in a µF field → "10"). */
export function formatField(value: number | null, unit: string): string {
  if (value === null) return "";
  return formatQuantity(value / splitUnit(unit).scale);
}

const SI_STEPS: [number, string][] = [
  [1e9, "G"],
  [1e6, "M"],
  [1e3, "k"],
  [1, ""],
  [1e-3, "m"],
  [1e-6, "µ"],
  [1e-9, "n"],
];

/** "1.23 mA": three significant digits with an SI prefix, for showing results. */
export function formatSI(
  value: number | null | undefined,
  unit: string,
): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  const abs = Math.abs(value);
  if (abs < 1e-12) return `0 ${unit}`;
  const [scale, prefix] = SI_STEPS.find(([s]) => abs >= s * 0.9995) ??
    SI_STEPS[SI_STEPS.length - 1];
  return `${Number((value / scale).toPrecision(3))} ${prefix}${unit}`;
}

export function formatPercent(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  return `${(value * 100).toFixed(1)} %`;
}
