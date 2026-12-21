import { computed, ref } from "vue";
import { defineStore } from "pinia";

import { pinia } from "@/pinia";
import { tools } from "@/tools/registry";

function findTool(id: string) {
  return tools.find((t) => t.id === id) ?? null;
}

function persistOnDeactivate(id: string): boolean {
  return findTool(id)?.persistOnDeactivate !== false;
}

export const useToolSessionStore = defineStore("toolSession", () => {
  const running = ref<Record<string, true>>({});
  const disposing = ref<Record<string, true>>({});
  const activeToolId = ref<string | null>(null);

  const inflight = new Map<string, Promise<void>>();

  const activeTool = computed(() => {
    const id = activeToolId.value;
    return id ? findTool(id) : null;
  });

  function isRunning(id: string): boolean {
    return !!running.value[id];
  }

  function isDisposing(id: string): boolean {
    return !!disposing.value[id];
  }

  async function waitDispose(id: string): Promise<void> {
    const pending = inflight.get(id);
    if (pending) {
      await pending;
    }
  }

  async function open(id: string): Promise<void> {
    const tool = findTool(id);
    if (!tool) {
      return;
    }
    await ensure(id);
    activeToolId.value = id;
  }

  /** 只保证会话开着（后台运行要用它的 store），不当作「进入了这个工具」。 */
  async function ensure(id: string): Promise<void> {
    await waitDispose(id);
    if (!running.value[id]) {
      running.value = { ...running.value, [id]: true };
    }
  }

  /** 回桌面：默认保活；persistOnDeactivate=false 时销毁。 */
  async function deactivate(): Promise<void> {
    const id = activeToolId.value;
    if (id && !persistOnDeactivate(id)) {
      await dispose(id);
    }
  }

  async function dispose(id: string): Promise<void> {
    await waitDispose(id);
    if (!running.value[id]) {
      return;
    }

    const run = (async () => {
      disposing.value = { ...disposing.value, [id]: true };
      try {
        const tool = findTool(id);
        await tool?.session?.dispose();
        // 状态不逐项重置：登记的 store 整体销毁，下次使用即全新实例
        for (const useStore of tool?.stores ?? []) {
          useStore(pinia).$dispose();
          // $dispose 只停 scope、清注册表；状态树里的条目留着，重建时会拿旧值水合
          delete pinia.state.value[useStore.$id];
        }
      } finally {
        const nextRunning = { ...running.value };
        delete nextRunning[id];
        running.value = nextRunning;
        const nextDisposing = { ...disposing.value };
        delete nextDisposing[id];
        disposing.value = nextDisposing;
        if (activeToolId.value === id) {
          activeToolId.value = null;
        }
      }
    })();

    inflight.set(id, run);
    try {
      await run;
    } finally {
      inflight.delete(id);
    }
  }

  return {
    running,
    activeToolId,
    activeTool,
    isRunning,
    isDisposing,
    open,
    ensure,
    deactivate,
    dispose,
  };
});
