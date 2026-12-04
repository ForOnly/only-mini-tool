import { computed, onScopeDispose, ref } from "vue";
import { defineStore } from "pinia";
import { Channel } from "@tauri-apps/api/core";

import type { ScriptRunEvent, ScriptRunRecord, ScriptRunResult } from "@/api/types";
import {
  cancelScriptRun,
  clearScriptRuns,
  deleteScriptRun,
  listScriptRuns,
  runScript,
} from "@/api/scripts";

/** 流式预览每路只留最近这么多字符（完整输出以结束后的结果为准） */
export const PREVIEW_TAIL_CHARS = 64 * 1024;
/** 流式输出的合帧间隔 */
const FLUSH_INTERVAL_MS = 30;

/** 截到最近 limit 个字符；截断点劈开代理对时丢掉开头的孤立低代理 */
function tail(text: string, limit: number): string {
  if (text.length <= limit) return text;
  const cut = text.slice(text.length - limit);
  const first = cut.charCodeAt(0);
  return first >= 0xdc00 && first <= 0xdfff ? cut.slice(1) : cut;
}

export const useScriptRunStore = defineStore("scriptRun", () => {
  const running = ref(false);
  const startedAt = ref<number | null>(null);
  const now = ref(0);
  /** 最近一次结束的运行；日志面板只显示当前脚本的那次结果 */
  const lastRun = ref<{ scriptId: number; result: ScriptRunResult } | null>(null);
  /** 运行中的流式预览（stdout / stderr 分开，和结束后的结果同一版式） */
  const liveStdout = ref("");
  const liveStderr = ref("");
  /** 当前脚本的运行历史 */
  const history = ref<ScriptRunRecord[]>([]);
  const historyScriptId = ref<number | null>(null);
  const historyLoaded = ref(false);

  const elapsedSecs = computed(() => {
    if (!running.value || startedAt.value == null) return null;
    return Math.max(0, Math.floor((now.value - startedAt.value) / 1000));
  });

  let ticker: ReturnType<typeof setInterval> | undefined;
  let flushTimer: ReturnType<typeof setTimeout> | undefined;
  const pending: Record<ScriptRunEvent["stream"], string> = { stdout: "", stderr: "" };

  function flush() {
    if (flushTimer !== undefined) {
      clearTimeout(flushTimer);
      flushTimer = undefined;
    }
    if (pending.stdout) {
      liveStdout.value = tail(liveStdout.value + pending.stdout, PREVIEW_TAIL_CHARS);
      pending.stdout = "";
    }
    if (pending.stderr) {
      liveStderr.value = tail(liveStderr.value + pending.stderr, PREVIEW_TAIL_CHARS);
      pending.stderr = "";
    }
  }

  /** 每段输出先攒着，按 FLUSH_INTERVAL_MS 合成一帧再写进响应式状态 */
  function onRunEvent(event: ScriptRunEvent) {
    pending[event.stream] += event.data;
    flushTimer ??= setTimeout(flush, FLUSH_INTERVAL_MS);
  }

  function stopTicker() {
    if (ticker !== undefined) {
      clearInterval(ticker);
      ticker = undefined;
    }
  }

  // 工具关闭时运行可能还在途：定时器随 store 销毁
  onScopeDispose(() => {
    stopTicker();
    if (flushTimer !== undefined) clearTimeout(flushTimer);
  });

  async function run(scriptId: number, params: Record<string, string>) {
    const channel = new Channel<ScriptRunEvent>();
    channel.onmessage = onRunEvent;

    running.value = true;
    startedAt.value = Date.now();
    now.value = startedAt.value;
    liveStdout.value = "";
    liveStderr.value = "";
    ticker = setInterval(() => {
      now.value = Date.now();
    }, 1000);

    try {
      const result = await runScript({ scriptId, params }, channel);
      lastRun.value = { scriptId, result };
      return result;
    } finally {
      stopTicker();
      flush();
      running.value = false;
      startedAt.value = null;
    }
  }

  async function cancel() {
    await cancelScriptRun();
  }

  function clearLog() {
    lastRun.value = null;
    liveStdout.value = "";
    liveStderr.value = "";
  }

  async function loadHistory(scriptId: number) {
    // 换了脚本先清空：旧脚本的历史不该在新脚本名下多留一刻
    if (historyScriptId.value !== scriptId) {
      history.value = [];
      historyLoaded.value = false;
    }
    historyScriptId.value = scriptId;
    const rows = await listScriptRuns(scriptId);
    // 请求期间又切了脚本：这份结果作废
    if (historyScriptId.value !== scriptId) return;
    history.value = rows;
    historyLoaded.value = true;
  }

  async function removeHistory(id: number) {
    await deleteScriptRun(id);
    history.value = history.value.filter((record) => record.id !== id);
  }

  async function clearHistory() {
    const scriptId = historyScriptId.value;
    if (scriptId == null) return;
    await clearScriptRuns(scriptId);
    history.value = [];
  }

  return {
    running,
    startedAt,
    elapsedSecs,
    lastRun,
    liveStdout,
    liveStderr,
    history,
    historyScriptId,
    historyLoaded,
    run,
    cancel,
    clearLog,
    loadHistory,
    removeHistory,
    clearHistory,
  };
});
