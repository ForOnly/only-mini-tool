import { ref } from "vue";
import { defineStore } from "pinia";

import type { ScriptRunResult } from "@/api/types";
import { cancelScriptRun, runScript } from "@/api/scripts";

export const useScriptRunStore = defineStore("scriptRun", () => {
  const running = ref(false);
  const startedAt = ref<number | null>(null);
  const lastResult = ref<ScriptRunResult | null>(null);

  async function run(scriptId: number, params: Record<string, string>) {
    running.value = true;
    startedAt.value = Date.now();
    lastResult.value = null;
    try {
      lastResult.value = await runScript({
        scriptId,
        params,
      });
      return lastResult.value;
    } finally {
      running.value = false;
      startedAt.value = null;
    }
  }

  async function cancel() {
    await cancelScriptRun();
  }

  function clearLog() {
    lastResult.value = null;
  }

  return {
    running,
    startedAt,
    lastResult,
    run,
    cancel,
    clearLog,
  };
});
