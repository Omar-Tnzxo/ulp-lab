import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en.json";
import ar from "./locales/ar.json";

export const SUPPORTED_LOCALES = ["en", "ar"] as const;
export type AppLocale = (typeof SUPPORTED_LOCALES)[number];

function applyDocumentDir(lang: string) {
  const rtl = lang === "ar";
  document.documentElement.dir = rtl ? "rtl" : "ltr";
  document.documentElement.lang = lang;
}

export function initI18n(initialLanguage: string) {
  const lng = SUPPORTED_LOCALES.includes(initialLanguage as AppLocale) ? initialLanguage : "en";
  applyDocumentDir(lng);

  void i18n.use(initReactI18next).init({
    resources: {
      en: { translation: en },
      ar: { translation: ar },
    },
    lng,
    fallbackLng: "en",
    interpolation: { escapeValue: false },
  });

  i18n.on("languageChanged", (l) => applyDocumentDir(l));

  return i18n;
}

export { i18n };
