import { onScopeDispose, ref } from "vue";
import { defineStore } from "pinia";
import type { UnlistenFn } from "@tauri-apps/api/event";

import { listScripts } from "@/api/scripts";
import type { ScriptSummary } from "@/api/types";
import { onAppEvent } from "@/platform/events";

/** 壳要用的脚本清单：托盘菜单里固定的、启动器里的、绑了全局快捷键的脚本都从这里取。
 *  不依赖脚本工具开会话——收在托盘里、工具没打开时这些入口照样要在。 */
export const useScriptDirectoryStore = defineStore("scriptDirectory", () => {
  const list = ref<ScriptSummary[]>([]);
  const loaded = ref(false);

  let unlisten: UnlistenFn | undefined;
  let watching = false;
  let disposed = false;
  onScopeDispose(() => {
    disposed = true;
    unlisten?.();
  });

  async function refresh(): Promise<void> {
    list.value = await listScripts();
    loaded.value = true;
    if (watching) return;
    watching = true;
    // 别的窗口增删改了脚本（固定、绑快捷键）就跟着刷新；订阅随 store 建立
    const stop = await onAppEvent("script-changed", () => {
      void refresh();
    });
    if (disposed) stop();
    else unlisten = stop;
  }

  /** 托盘菜单里列出的固定脚本 */
  function pinned(limit: number): ScriptSummary[] {
    return list.value.filter((item) => item.pinned).slice(0, limit);
  }

  return { list, loaded, refresh, pinned };
});
