import { getAllWebviewWindows } from "@tauri-apps/api/webviewWindow";
import { defineStore } from "pinia";

import { useAppSettingsStore } from "@/composables/appSettingsStore";
import { notify } from "@/platform/notifications";
import type { NotificationCategory } from "@/platform/toolTypes";

/** 系统通知只发给「人可能已经离开」的后台结果；应用的窗口在前台时只用应用内反馈。 */
export const useNotificationStore = defineStore("notification", () => {
  const settings = useAppSettingsStore();

  function enabled(category: NotificationCategory): boolean {
    return settings.notify.all && settings.notify[category];
  }

  async function appFocused(): Promise<boolean> {
    try {
      for (const window of await getAllWebviewWindows()) {
        if (await window.isFocused()) return true;
      }
      return false;
    } catch {
      return document.hasFocus();
    }
  }

  /** 后台结果（脚本跑完、识别完成）：有窗口在前台就不发 */
  async function background(
    category: NotificationCategory,
    title: string,
    body: string,
  ): Promise<void> {
    if (!enabled(category) || (await appFocused())) return;
    notify(title, body);
  }

  /** 人可能本来就不在的提醒（首次收进托盘）：不看焦点；没有分类的只看总开关。
   *  返回发没发出去：没发时调用方得给自己留一条应用内提示 */
  async function push(
    category: NotificationCategory | null,
    title: string,
    body: string,
  ): Promise<boolean> {
    if (category === null ? settings.notify.all : enabled(category)) {
      notify(title, body);
      return true;
    }
    return false;
  }

  return { enabled, background, push };
});
