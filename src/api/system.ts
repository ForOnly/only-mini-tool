import { invoke } from "@tauri-apps/api/core";

import type { AutostartStatus, NotificationState } from "./types";

/** 关闭主窗口 = 收进托盘：只隐藏，界面与运行中的任务都保留。 */
export function hideMainWindow(): Promise<void> {
  return invoke("hide_main_window");
}

/** 托盘左键：主窗口在屏幕上且在前台就收起，否则显示并聚焦。 */
export function toggleMainWindow(): Promise<void> {
  return invoke("toggle_main_window");
}

export function quitApp(): Promise<void> {
  return invoke("quit_app");
}

export function getAutostart(): Promise<AutostartStatus> {
  return invoke<AutostartStatus>("get_autostart");
}

export function setAutostart(enabled: boolean): Promise<void> {
  return invoke("set_autostart", { enabled });
}

export function getNotificationState(): Promise<NotificationState> {
  return invoke<NotificationState>("get_notification_state");
}
