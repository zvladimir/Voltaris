import type { DiodePoint } from "./ipc";

/** The forward points as the text of the inspector: one `current voltage` pair per line. */
export function diodeToText(points: readonly DiodePoint[]): string {
  return points.map((p) => `${p.current ?? 0} ${p.voltage ?? 0}`).join("\n");
}

/**
 * Reads `current voltage` pairs, one per line (commas or semicolons also separate), skipping
 * empty lines and `#` comments. `null` when a line is not two usable numbers or a current
 * repeats: the caller keeps the field open then.
 */
export function textToDiode(text: string): DiodePoint[] | null {
  const out: DiodePoint[] = [];
  for (const line of text.split("\n")) {
    const trimmed = line.replace(/#.*/, "").trim();
    if (trimmed === "") continue;
    const parts = trimmed.split(/[\s,;]+/);
    if (parts.length !== 2) return null;
    const [current, voltage] = parts.map(Number);
    if (
      !Number.isFinite(current) || !Number.isFinite(voltage) || current <= 0
    ) return null;
    out.push({ current, voltage });
  }
  out.sort((a, b) => (a.current ?? 0) - (b.current ?? 0));
  for (let i = 1; i < out.length; i++) {
    if ((out[i].current ?? 0) <= (out[i - 1].current ?? 0)) return null;
  }
  return out;
}
