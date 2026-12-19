import type { LibraryEntry } from "./ipc";

export function entryName(e: LibraryEntry, lang: string): string {
  return e.component.name[lang] ?? e.component.name.en ?? e.component.id;
}

/**
 * Entries matching `query` (every word must appear in the name or category), best first:
 * names that start with the query, then names containing it, then category matches.
 * An empty query keeps the original order.
 */
export function searchLibrary(
  library: LibraryEntry[],
  query: string,
  lang: string,
): LibraryEntry[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return library;
  const scored: [number, LibraryEntry][] = [];
  for (const e of library) {
    const name = entryName(e, lang).toLowerCase();
    const haystack =
      `${name} ${e.component.category.toLowerCase()} ${e.component.id.toLowerCase()}`;
    if (!words.every((w) => haystack.includes(w))) continue;
    const score = name.startsWith(words[0])
      ? 0
      : words.every((w) => name.includes(w))
      ? 1
      : 2;
    scored.push([score, e]);
  }
  // Array.prototype.sort is stable, so equal scores keep the library order.
  return scored.sort((a, b) => a[0] - b[0]).map(([, e]) => e);
}
