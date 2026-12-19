// The long manual, a Markdown file per language next to this one. It is imported as text, so it
// is translated by editing the file, without touching the JSON texts of the window.
import en from "./manual/en.md?raw";
import eo from "./manual/eo.md?raw";
import ru from "./manual/ru.md?raw";

const MANUAL: Record<string, string | undefined> = { en, eo, ru };

/** The long manual in `language`, or `null` when that language has none (the short help is shown). */
export function manualIn(language: string): string | null {
  return MANUAL[language.split("-")[0].toLowerCase()] ?? null;
}
