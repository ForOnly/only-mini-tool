import { onBeforeUnmount, onMounted } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { hideMainWindow } from "@/api/system";
import { useAppSettingsStore } from "@/composables/appSettingsStore";
import { useMessageStore } from "@/composables/messageStore";
import { i18n } from "@/i18n";
import { useNotificationStore } from "@/platform/notificationStore";
import { useTrayStore } from "@/platform/trayStore";
import { useExitStore } from "@/shell/exitStore";

const TRAY_HINT_KEY = "app.trayHintShown";
const { t } = i18n.global;

/** 主窗口关闭保护。关闭按钮与系统关闭（Alt+F4）都经 close-requested，在这里统一接管：
 *  默认收进托盘——什么都没丢，不问，界面与运行中的任务原样保留；设置改成「直接退出」、
 *  或托盘没建起来时，才走退出保护。
 *  注册了 onCloseRequested 后关窗由 JS 收尾：处理函数不拦截时 Tauri 的封装调用 destroy()——
 *  主窗口因此需要 core:window:allow-destroy；处理函数一旦抛错，destroy() 不会执行，窗口就关不掉。 */
export function useMainCloseGuard() {
  const settings = useAppSettingsStore();
  const tray = useTrayStore();
  const exit = useExitStore();
  const notifications = useNotificationStore();
  let unlisten: (() => void) | null = null;

  onMounted(async () => {
    try {
      unlisten = await getCurrentWindow().onCloseRequested(async (event) => {
        await event.preventDefault();
        const toTray = settings.closeBehavior === "tray" && tray.available;
        if (!toTray) {
          await exit.request();
          return;
        }
        try {
          await hideMainWindow();
        } catch (err) {
          useMessageStore().report(err);
          return;
        }
        // 第一次收起说明一次：程序还在后台，图标可能在溢出菜单里
        let shown = false;
        try {
          shown = localStorage.getItem(TRAY_HINT_KEY) !== null;
          localStorage.setItem(TRAY_HINT_KEY, "1");
        } catch {
          /* 存储不可用：这次照样提示 */
        }
        if (!shown) {
          await notifications.push(null, t("tray.hintTitle"), t("tray.hintBody"));
        }
      });
    } catch {
      /* 非 Tauri 环境：没有窗口可关 */
    }
  });

  onBeforeUnmount(() => unlisten?.());
}
