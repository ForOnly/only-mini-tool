import { computed, ref, watch } from "vue";
import { defineStore } from "pinia";

import { getAppearance, getSetting, setSetting } from "@/api/settings";
import type { AppearanceDto, ColorScheme, UiTheme } from "@/api/types";
import { i18n } from "@/i18n";
import { onAppEvent } from "@/platform/events";
import { UI_THEME } from "@/settings/system/keys";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { formatAppError } from "@/utils/error";

/** 界面动效：system 跟随系统的「减少动画」，on / off 强制开 / 关 */
export type MotionPreference = "system" | "on" | "off";

/** 纯前端偏好，记在本机 localStorage；与后端 settings 的 ui.* 不是一回事 */
const MOTION_KEY = "ui.motion";

// 启动引导在 createApp 之前就会调用本 store，取不到组件内的 useI18n，只能走全局实例
function applyDocumentScheme(scheme: ColorScheme) {
  document.documentElement.dataset.scheme = scheme;
}

function applyDocumentMotion(reduced: boolean) {
  document.documentElement.dataset.motion = reduced ? "off" : "on";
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
      errorMessage.value = formatAppError(error, i18n.global.t);
    }
  }

  async function setTheme(theme: UiTheme) {
    try {
      await setSetting(UI_THEME, theme);
      await refresh();
      errorMessage.value = null;
    } catch (error) {
      errorMessage.value = formatAppError(error, i18n.global.t);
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

  // 动效偏好不走后端、不广播：别的窗口改了，靠 storage 事件跟上
  const motionRaw = usePersistedRef<MotionPreference>(MOTION_KEY, "system");
  const motionPreference = computed<MotionPreference>(() =>
    motionRaw.value === "on" || motionRaw.value === "off" ? motionRaw.value : "system",
  );
  window.addEventListener("storage", (event) => {
    if (event.key === MOTION_KEY && event.newValue != null) {
      motionRaw.value = event.newValue as MotionPreference;
    }
  });

  const motionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
  const osReduce = ref(motionQuery.matches);
  // 监听挂在 store 上，和应用同生命周期，不用单独清
  motionQuery.addEventListener("change", (event) => {
    osReduce.value = event.matches;
  });

  const motionReduced = computed(() =>
    motionPreference.value === "system" ? osReduce.value : motionPreference.value === "off",
  );
  // 首帧就要有 data-motion，CSS 里所有「减少动效」的分支都挂在它上面
  applyDocumentMotion(motionReduced.value);
  watch(motionReduced, applyDocumentMotion);

  function setMotion(value: MotionPreference) {
    motionRaw.value = value;
  }

  return {
    appearance,
    errorMessage,
    motionPreference,
    motionReduced,
    refresh,
    watchRemote,
    setTheme,
    setMotion,
    loadStoredTheme,
  };
});
