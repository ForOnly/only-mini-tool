import type { UnlistenFn } from "@tauri-apps/api/event";
import { getAllWebviewWindows } from "@tauri-apps/api/webviewWindow";
import { reactive, ref } from "vue";
import { defineStore } from "pinia";

import { quitApp } from "@/api/system";
import { disposeAllTerminals, terminalList } from "@/api/terminal";
import type { EditorDirty } from "@/api/types";
import { i18n } from "@/i18n";
import { useMessageStore } from "@/composables/messageStore";
import { onInterWindowEvent } from "@/platform/events";
import { useHotkeyStore } from "@/platform/hotkeyStore";
import { revealMainWindow } from "@/platform/mainWindow";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { tools } from "@/tools/registry";

const { t } = i18n.global;

/** 编辑器子窗口里未保存的脚本，窗口自己报上来（key 是脚本 id）：主窗口不知道那些窗口里的状态。 */
export const editorDirty = reactive(new Map<number, EditorDirty>());

/** 退出应用：逐项点名会丢什么，有才问；确认后全部结束再退。关闭主窗口默认只是收进托盘，不走这里。 */
export const useExitStore = defineStore("exit", () => {
  const session = useToolSessionStore();
  const open = ref(false);
  const message = ref("");
  const exiting = ref(false);

  let unlisten: UnlistenFn | undefined;

  /** 订阅编辑器子窗口的未保存状态，首次调用时建立 */
  async function watchEditors(): Promise<void> {
    unlisten ??= await onInterWindowEvent("editor-dirty", (event) => {
      const state = event.payload;
      if (state.dirty) editorDirty.set(state.scriptId, state);
      else editorDirty.delete(state.scriptId);
    });
  }

  /** 会丢的东西：各工具的、编辑器子窗口里未保存的脚本、还开着 shell 的终端。安装更新前也用它点名。 */
  async function reasons(): Promise<string[]> {
    const out: string[] = [];
    for (const tool of tools) {
      if (!session.isRunning(tool.id)) continue;
      out.push(...(tool.session?.closeWarnings?.() ?? []));
      out.push(...(tool.session?.exitWarnings?.() ?? []));
    }
    // 关掉时没来得及报「已保存」的编辑器窗口不算：窗口都不在了，没有东西可丢
    const windows = await getAllWebviewWindows();
    for (const [scriptId, state] of editorDirty) {
      if (windows.some((window) => window.label === `editor-script-${scriptId}`)) {
        out.push(t("shell.exitConfirmEditorDirty", { name: state.name }));
      }
    }
    const terminals = await terminalList().catch(() => []);
    if (terminals.length) {
      out.push(t("shell.exitConfirmTerminals", { count: terminals.length }));
    }
    return out;
  }

  /** 一次退出请求在途。reasons() 要等后端：双击「退出」会并发跑两次 confirmExit */
  let requesting = false;

  async function request(): Promise<void> {
    if (exiting.value || requesting) return;
    requesting = true;
    try {
      let list: string[];
      try {
        list = await reasons();
      } catch (err) {
        // 判断本身出错也要走确认，不能带着异常把退出变成直接杀。
        // 提示常驻：紧接着的确认框会盖住消息条，关掉它之后还要看得到原因
        useMessageStore().report(err, { duration: 0 });
        list = [t("shell.closeConfirmUnknown")];
      }
      if (!list.length) {
        await confirmExit();
        return;
      }
      // 确认框开在主窗口里：从托盘退出时它多半收着，先叫到前台。叫不动也照常问，提示同样常驻
      await revealMainWindow().catch((err: unknown) =>
        useMessageStore().report(err, { duration: 0 }),
      );
      message.value = list.join("\n");
      open.value = true;
    } finally {
      requesting = false;
    }
  }

  async function confirmExit(): Promise<void> {
    open.value = false;
    exiting.value = true;
    try {
      // 先让各工具收尾（取消运行、清临时文件），再关子窗口，最后退出
      for (const id of Object.keys(session.running)) {
        await session.dispose(id);
      }
      await disposeAllTerminals();
      // 子窗口关不掉不挡退出：进程一退它们也就没了
      for (const window of await getAllWebviewWindows()) {
        if (window.label === "main") continue;
        try {
          await window.destroy();
        } catch (err) {
          console.error("[exit] destroy window failed:", window.label, err);
        }
      }
      await useHotkeyStore().releaseAll();
      await quitApp();
    } catch (err) {
      // 常驻：退出没走完、应用还活着，而人多半不在窗口里（从托盘点的退出）。
      // 快捷键可能已经全放掉了：登记回去
      void useHotkeyStore().sync();
      useMessageStore().report(err, { duration: 0 });
    } finally {
      exiting.value = false;
    }
  }

  function cancel(): void {
    open.value = false;
  }

  return { open, message, exiting, watchEditors, reasons, request, confirmExit, cancel };
});
