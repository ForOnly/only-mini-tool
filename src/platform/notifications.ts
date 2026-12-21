import { sendNotification } from "@tauri-apps/plugin-notification";

/** 发一条系统通知。桌面端没有权限申请这一步，显示与否由系统决定；
 *  插件的 isPermissionGranted 不能用：它在 Windows 上恒为 false。 */
export function notify(title: string, body: string): void {
  sendNotification({ title, body });
}
