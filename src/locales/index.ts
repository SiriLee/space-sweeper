import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import enUS from "./en-US.json";
import zhCN from "./zh-CN.json";

export type ResolvedLanguage = "zh-CN" | "en-US";

export function resolveLanguage(setting: string | undefined): ResolvedLanguage {
  if (setting === "zh-CN" || setting === "en-US") return setting;
  const candidate =
    typeof navigator !== "undefined" && navigator.language ? navigator.language : "en-US";
  return candidate.toLowerCase().startsWith("zh") ? "zh-CN" : "en-US";
}

export function applyLanguage(setting: string | undefined): ResolvedLanguage {
  const language = resolveLanguage(setting);
  if (i18n.language !== language) void i18n.changeLanguage(language);
  if (typeof document !== "undefined") document.documentElement.lang = language;
  return language;
}

void i18n.use(initReactI18next).init({
  resources: {
    "zh-CN": { translation: zhCN },
    "en-US": { translation: enUS },
  },
  lng: resolveLanguage("system"),
  fallbackLng: "en-US",
  supportedLngs: ["zh-CN", "en-US"],
  interpolation: { escapeValue: false },
  returnEmptyString: false,
  initImmediate: false,
  react: { useSuspense: false },
});

export default i18n;
