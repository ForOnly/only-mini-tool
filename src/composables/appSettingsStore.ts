import { emit, listen } from "@tauri-apps/api/event";
import { reactive, ref } from "vue";
import { defineStore } from "pinia";

import { getSetting, setSetting } from "@/api/settings";
import { getAutostart, getNotificationState, setAutostart } from "@/api/system";
import type { AutostartStatus } from "@/api/types";
import { applyLocale } from "@/i18n/locale";
import {
  CLOSE_BEHAVIOR,
  HOTKEY_LAUNCHER,
  HOTKEY_SCREENSHOT,
  NOTIFY_ENABLED,
  NOTIFY_OCR,
  NOTIFY_SCRIPT,
  NOTIFY_UPDATE,
  UI_LOCALE,
} from "@/settings/system/keys";

export type CloseBehavior = "tray" | "quit";
export type LocalePreference = "system" | "zh-CN" | "en";

/** 壳自己关心的系统设置：关闭行为、通知开关、两个全局快捷键、界面语言、开机自启。 */
export const useAppSettingsStore = defineStore("appSettings", () => {
  const loaded = ref(false);
  const closeBehavior = ref<CloseBehavior>("tray");
  /** 规范写法；空串 = 不绑定 */
  const launcherHotkey = ref("");
  const screenshotHotkey = ref("");
  const locale = ref<LocalePreference>("system");
  const notify = reactive({ all: true, script: true, ocr: true, update: true });
  /** 系统层面关了本应用的通知时，设置页要提示：这时应用里的开关开着也发不出去 */
  const systemNotificationsEnabled = ref(true);
  const autostart = ref<AutostartStatus | null>(null);

  async function refresh(): Promise<void> {
    const [close, hotkey, screenshot, language, all, script, ocr, update, system] =
      await Promise.all([
        getSetting(CLOSE_BEHAVIOR),
        getSetting(HOTKEY_LAUNCHER),
        getSetting(HOTKEY_SCREENSHOT),
        getSetting(UI_LOCALE),
        getSetting(NOTIFY_ENABLED),
        getSetting(NOTIFY_SCRIPT),
        getSetting(NOTIFY_OCR),
        getSetting(NOTIFY_UPDATE),
        getNotificationState(),
      ]);
    closeBehavior.value = close === "quit" ? "quit" : "tray";
    launcherHotkey.value = hotkey ?? "";
    screenshotHotkey.value = screenshot ?? "";
    locale.value = language === "zh-CN" || language === "en" ? language : "system";
    notify.all = all !== "false";
    notify.script = script !== "false";
    notify.ocr = ocr !== "false";
    notify.update = update !== "false";
    systemNotificationsEnabled.value = system.systemEnabled;
    loaded.value = true;
  }

  async function refreshAutostart(): Promise<void> {
    autostart.value = await getAutostart();
  }

  async function setCloseBehavior(value: CloseBehavior): Promise<void> {
    await setSetting(CLOSE_BEHAVIOR, value);
    closeBehavior.value = value;
  }

  /** 只管保存；能不能注册成功由快捷键 store 处理 */
  async function setLauncherHotkey(canonical: string): Promise<void> {
    await setSetting(HOTKEY_LAUNCHER, canonical);
    launcherHotkey.value = canonical;
  }

  async function setScreenshotHotkey(canonical: string): Promise<void> {
    await setSetting(HOTKEY_SCREENSHOT, canonical);
    screenshotHotkey.value = canonical;
  }

  async function setLocale(value: LocalePreference): Promise<void> {
    await setSetting(UI_LOCALE, value);
    locale.value = value;
    applyLocale(value);
    // 终端、编辑器、启动器这些窗口各自订阅，跟着切
    await emit("locale-changed", value);
  }

  /** 订阅别的窗口改的语言；每个窗口由入口注册一次。 */
  async function watchLocale(): Promise<void> {
    await listen<LocalePreference>("locale-changed", (event) => {
      locale.value = event.payload;
      applyLocale(event.payload);
    });
  }

  async function setNotifyFlag(flag: keyof typeof notify, value: boolean): Promise<void> {
    const key = {
      all: NOTIFY_ENABLED,
      script: NOTIFY_SCRIPT,
      ocr: NOTIFY_OCR,
      update: NOTIFY_UPDATE,
    }[flag];
    await setSetting(key, value ? "true" : "false");
    notify[flag] = value;
  }

  async function setAutostartEnabled(value: boolean): Promise<void> {
    await setAutostart(value);
    await refreshAutostart();
  }

  return {
    loaded,
    closeBehavior,
    launcherHotkey,
    screenshotHotkey,
    locale,
    notify,
    systemNotificationsEnabled,
    autostart,
    refresh,
    refreshAutostart,
    setCloseBehavior,
    setLauncherHotkey,
    setScreenshotHotkey,
    setLocale,
    watchLocale,
    setNotifyFlag,
    setAutostartEnabled,
  };
});
