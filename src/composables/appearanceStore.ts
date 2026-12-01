import { ref } from "vue";
import { defineStore } from "pinia";

import { getAppearance, getSetting, setSetting } from "@/api/settings";
import type { AppearanceDto, ColorScheme, UiTheme } from "@/api/types";
import { i18n } from "@/i18n";
import { onAppEvent } from "@/platform/events";
import { UI_THEME } from "@/settings/system/keys";
import { formatAppError } from "@/utils/error";

// 启动引导在 createApp 之前就会调用本 store，取不到组件内的 useI18n
const tr = (key: string) => i18n.global.t(key);

function applyDocumentScheme(scheme: ColorScheme) {
  document.documentElement.dataset.scheme = scheme;
}

export const useAppearanceStore = defineStore("appearance", () => {
  const appearance = ref<AppearanceDto | null>(null);
  const errorMessage = ref<string | null>(null);

  async function refresh() {
    try {
      appearance.value = await getAppearance();
      if (appearance.value) {
        applyDocumentScheme(appearance.value.resolved);
      }
      errorMessage.value = null;
    } catch (error) {
      errorMessage.value = formatAppError(error, tr);
    }
  }

  async function setTheme(theme: UiTheme) {
    try {
      await setSetting(UI_THEME, theme);
      await refresh();
      errorMessage.value = null;
    } catch (error) {
      errorMessage.value = formatAppError(error, tr);
    }
  }

  /** 订阅后端主题广播；每个窗口由入口注册一次。 */
  async function watchRemote(): Promise<void> {
    try {
      await onAppEvent("appearance-changed", (dto) => {
        appearance.value = dto;
        applyDocumentScheme(dto.resolved);
      });
    } catch {
      /* 非 Tauri 环境：没有事件源 */
    }
  }

  async function loadStoredTheme(): Promise<UiTheme> {
    const value = await getSetting(UI_THEME);
    if (value === "light" || value === "dark" || value === "system") {
      return value;
    }
    return "system";
  }

  return {
    appearance,
    errorMessage,
    refresh,
    watchRemote,
    setTheme,
    loadStoredTheme,
  };
});
