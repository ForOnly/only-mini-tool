import { i18n } from "@/i18n";
import type { LocalePreference } from "@/composables/appSettingsStore";

export type ResolvedLocale = "zh-CN" | "en";

/** 「跟随系统」按 WebView 报告的系统语言算：中文一律用简体中文，其余用英文 */
export function resolveLocale(
  preference: LocalePreference,
  systemLanguage: string,
): ResolvedLocale {
  if (preference !== "system") return preference;
  return systemLanguage.toLowerCase().startsWith("zh") ? "zh-CN" : "en";
}

export function applyLocale(preference: LocalePreference): void {
  const resolved = resolveLocale(preference, navigator.language);
  i18n.global.locale.value = resolved;
  document.documentElement.lang = resolved;
}
