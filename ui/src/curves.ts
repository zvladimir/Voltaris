import type { EfficiencyCurve } from "./ipc";
import { formatQuantity, parseQuantity } from "./units";

/**
 * Curves as text, one line per input voltage: `12: 0.01=0.62, 0.1=0.85, 1=0.92`
 * (Vin in V, then Iout in A = efficiency; efficiency may be written as `92%`).
 */
export function curvesToText(curves: EfficiencyCurve[]): string {
  return curves
    .map(
      (c) =>
        `${formatQuantity(c.vin)}: ` +
        c.points.map((p) =>
          `${formatQuantity(p.iout)}=${formatQuantity(p.eta)}`
        ).join(", "),
    )
    .join("\n");
}

/** Returns null when the text is not valid; the core checks ordering and ranges. */
export function textToCurves(text: string): EfficiencyCurve[] | null {
  const curves: EfficiencyCurve[] = [];
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    const [head, rest, ...extra] = line.split(":");
    if (rest === undefined || extra.length > 0) return null;
    const vin = parseQuantity(head, "V");
    if (vin === null) return null;
    const points = [];
    for (const item of rest.split(/[,;]/)) {
      if (item.trim() === "") continue;
      const [i, e, ...more] = item.split("=");
      if (e === undefined || more.length > 0) return null;
      const iout = parseQuantity(i, "A");
      const eta = parseQuantity(e, "");
      if (iout === null || eta === null) return null;
      points.push({ iout, eta });
    }
    if (points.length === 0) return null;
    curves.push({ vin, points });
  }
  return curves;
}
