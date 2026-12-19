// What the window remembers on this machine (not in the project): one place that reads and writes
// the browser storage. Storage can be missing, full or hold text that is not what was written;
// none of that may break the window, so a failed read gives the fallback and a failed write is
// dropped (the setting then lasts for this session only).

function storage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

/** The text stored under `key`, or `null`. */
export function readText(key: string): string | null {
  try {
    return storage()?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

export function writeText(key: string, text: string): void {
  try {
    storage()?.setItem(key, text);
  } catch {
    // not remembered
  }
}

export function remove(key: string): void {
  try {
    storage()?.removeItem(key);
  } catch {
    // nothing remembered anyway
  }
}

/** The JSON stored under `key`; `null` when there is none or it cannot be read. */
export function readJson(key: string): unknown {
  const text = readText(key);
  if (text === null) return null;
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

export function writeJson(key: string, value: unknown): void {
  writeText(key, JSON.stringify(value));
}

/** A stored object of booleans by name (open sections, folded branches); `{}` if unreadable. */
export function readFlags(key: string): Record<string, boolean> {
  const value = readJson(key);
  if (value === null || typeof value !== "object" || Array.isArray(value)) return {};
  const flags: Record<string, boolean> = {};
  for (const [name, flag] of Object.entries(value)) {
    if (typeof flag === "boolean") flags[name] = flag;
  }
  return flags;
}
