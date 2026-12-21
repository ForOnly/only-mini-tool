import { getCurrentWindow } from "@tauri-apps/api/window";

/** 把主窗口叫到前台：托盘、启动器、通知回来时用。收在托盘里或最小化的窗口要先还原再聚焦。 */
export async function revealMainWindow(): Promise<void> {
  const main = getCurrentWindow();
  await main.unminimize();
  await main.show();
  await main.setFocus();
}
