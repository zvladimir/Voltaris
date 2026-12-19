// Languages of the window and where the choice is remembered. Kept apart from i18n.ts so that the
// settings store and the i18n setup can share it without importing each other.

/** A language the interface, the tips and the help are written in. */
export const LANGUAGES = [
  { id: "en", name: "English" },
  { id: "ru", name: "Русский" },
  { id: "eo", name: "Esperanto" },
] as const;

export type Language = (typeof LANGUAGES)[number]["id"];

/** The key of the per-machine preferences in the browser storage (see `settings.ts`). */
export const SETTINGS_KEY = "voltaris.settings.v1";

/** A stored choice, or English when there is none or it names another language. */
export function savedLanguage(saved: unknown): Language {
  return LANGUAGES.some((l) => l.id === saved) ? saved as Language : "en";
}
