import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";

/** 主窗口关闭保护：有未保存的脚本草稿或脚本正在运行时先确认。
 *  标题栏关闭与系统关闭（Alt+F4）都经 close-requested，在此统一拦截。
 *  注册了 onCloseRequested 后关窗由 JS 收尾：处理函数不拦截时 Tauri 的封装调用 destroy()——
 *  主窗口因此需要 core:window:allow-destroy；处理函数一旦抛错，destroy() 不会执行，窗口就关不掉。 */
export function useMainCloseGuard() {
  const { t } = useI18n();
  const open = ref(false);
  const message = ref("");
  let approved = false;
  let unlisten: (() => void) | null = null;

  /** 事件发生时才取 store：脚本工具关闭时其 store 会被销毁重建，提前持有会读到旧实例 */
  function pendingReasons(): string[] {
    const doc = useScriptDocStore();
    const run = useScriptRunStore();
    return [
      doc.dirty ? t("shell.closeConfirmUnsaved") : null,
      run.running ? t("shell.closeConfirmRunning") : null,
    ].filter((reason): reason is string => reason !== null);
  }

  /** 判断本身出错时也要走确认，不能带着异常结束把窗口困住 */
  function safeReasons(): string[] {
    try {
      return pendingReasons();
    } catch (err) {
      console.error("[closeGuard] failed to inspect unsaved state", err);
      return [t("shell.closeConfirmUnknown")];
    }
  }

  onMounted(async () => {
    try {
      unlisten = await getCurrentWindow().onCloseRequested(async (event) => {
        if (approved) {
          return;
        }
        const reasons = safeReasons();
        if (reasons.length === 0) {
          return;
        }
        message.value = reasons.join("\n");
        open.value = true;
        await event.preventDefault();
      });
    } catch {
      /* 非 Tauri 环境：没有窗口可关 */
    }
  });

  onBeforeUnmount(() => unlisten?.());

  async function confirm() {
    open.value = false;
    approved = true;
    try {
      await getCurrentWindow().close();
    } catch {
      approved = false;
    }
  }

  function cancel() {
    open.value = false;
  }

  return { open, message, confirm, cancel };
}
