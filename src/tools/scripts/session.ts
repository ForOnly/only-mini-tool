import { i18n } from "@/i18n";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";

/** 关闭会丢的东西：未保存的草稿、运行中的脚本。
 *  主窗口关闭保护与启动器的「关闭工具」共用。调用时才取 store：脚本工具关闭时
 *  其 store 会被销毁重建，提前持有会读到旧实例。 */
export function scriptCloseReasons(): string[] {
  const doc = useScriptDocStore();
  const run = useScriptRunStore();
  return [
    doc.dirty ? i18n.global.t("shell.closeConfirmUnsaved") : null,
    run.running ? i18n.global.t("shell.closeConfirmRunning") : null,
  ].filter((reason): reason is string => reason !== null);
}

/** 脚本库会话：关闭时取消运行中的脚本；状态随 store 销毁（见 registry 的 stores）。 */
export const scriptsSession = {
  async dispose(): Promise<void> {
    const run = useScriptRunStore();
    if (run.running) {
      await run.cancel().catch(() => {
        /* ignore */
      });
    }
  },
  closeWarnings: scriptCloseReasons,
};
