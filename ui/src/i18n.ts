import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import { LANGUAGES, savedLanguage, SETTINGS_KEY } from "./language";
import { readJson } from "./localStore";
import en from "./locales/en.json";
import eo from "./locales/eo.json";
import ru from "./locales/ru.json";

// English is the source language; Russian and Esperanto are complete translations. A key missing
// from a translation falls back to English.
const stored = readJson(SETTINGS_KEY) as { language?: unknown } | null;
const lng = savedLanguage(stored?.language);

void i18n.use(initReactI18next).init({
  resources: {
    en: { translation: en },
    ru: { translation: ru },
    eo: { translation: eo },
  },
  lng,
  fallbackLng: "en",
  supportedLngs: LANGUAGES.map((l) => l.id),
  interpolation: { escapeValue: false },
});

if (typeof document !== "undefined") document.documentElement.lang = lng;

// A window opened next to the program (the help) follows a language change made in another one.
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key !== SETTINGS_KEY || !e.newValue) return;
    let stored: unknown = null;
    try {
      stored = JSON.parse(e.newValue);
    } catch {
      return;
    }
    const language = savedLanguage(
      (stored as { language?: unknown } | null)?.language,
    );
    if (language === i18n.language) return;
    document.documentElement.lang = language;
    void i18n.changeLanguage(language);
  });
}

export default i18n;
