import { computed, onScopeDispose, reactive, ref } from "vue";
import { defineStore } from "pinia";
import { Channel } from "@tauri-apps/api/core";

import type { FinishedTask } from "@/platform/toolTypes";
import type {
  ScriptRunEvent,
  ScriptRunOutput,
  ScriptRunRecord,
  ScriptRunResult,
} from "@/api/types";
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
/** 活动面板里「最近完成」保留的条数 */
const RECENT_LIMIT = 20;

/** 截到最近 limit 个字符。优先落在换行处：行首不会被劈开的转义序列和代理对，
 *  日志区按行解 ANSI 时不会漏出半截颜色码；一行就超过 limit 的才硬切 */
function tail(text: string, limit: number): string {
  if (text.length <= limit) return text;
  const hard = text.length - limit;
  const boundary = Math.max(text.lastIndexOf("\n", hard), text.lastIndexOf("\r", hard));
  const cut = boundary >= 0 ? text.slice(boundary + 1) : text.slice(hard);
  const first = cut.charCodeAt(0);
  return first >= 0xdc00 && first <= 0xdfff ? cut.slice(1) : cut;
}

/** 一个脚本的运行状态。不同脚本可以同时运行，状态各存各的。 */
export interface ScriptRunState {
  running: boolean;
  startedAt: number | null;
  /** 运行中的流式预览（stdout / stderr 分开，和结束后的结果同一版式） */
  liveStdout: string;
  liveStderr: string;
  /** 最近一次跑完的结果；启动失败时保留上一次的 */
  result: ScriptRunResult | null;
}

function idleState(): ScriptRunState {
  return { running: false, startedAt: null, liveStdout: "", liveStderr: "", result: null };
}

/** 从历史里打开的那次运行：记录本身加上保存下来的输出 */
export interface RunSnapshot {
  record: ScriptRunRecord;
  output: ScriptRunOutput;
}

export const useScriptRunStore = defineStore("scriptRun", () => {
  const runs = reactive(new Map<number, ScriptRunState>());
  const now = ref(0);
  /** 本窗口里结束的运行次数（含启动失败）：列表页在前台时据此刷新卡片 */
  const finishedSeq = ref(0);
  /** 当前脚本的运行历史 */
  const history = ref<ScriptRunRecord[]>([]);
  const historyScriptId = ref<number | null>(null);
  const historyLoaded = ref(false);

  const runningIds = computed(() =>
    [...runs.entries()].filter(([, state]) => state.running).map(([scriptId]) => scriptId),
  );
  /** 有没有脚本在跑（主窗口关闭保护与会话销毁看这个） */
  const running = computed(() => runningIds.value.length > 0);

  /** 取某脚本的状态，没有就建一份空闲的。返回的是响应式对象，可以直接绑到界面。 */
  function stateOf(scriptId: number): ScriptRunState {
    let state = runs.get(scriptId);
    if (!state) {
      // 先做成响应式再存：存裸对象的话，之后通过它改字段不会触发依赖它的计算
      state = reactive(idleState());
      runs.set(scriptId, state);
    }
    return state;
  }

  function isRunning(scriptId: number): boolean {
    return runs.get(scriptId)?.running ?? false;
  }

  function elapsedOf(scriptId: number): number | null {
    const state = runs.get(scriptId);
    if (!state?.running || state.startedAt == null) return null;
    return Math.max(0, Math.floor((now.value - state.startedAt) / 1000));
  }

  let ticker: ReturnType<typeof setInterval> | undefined;

  function startTicker() {
    ticker ??= setInterval(() => {
      now.value = Date.now();
    }, 1000);
  }

  function stopTicker() {
    if (ticker !== undefined) {
      clearInterval(ticker);
      ticker = undefined;
    }
  }

  // 工具关闭时运行可能还在途：定时器随 store 销毁
  onScopeDispose(stopTicker);

  async function run(scriptId: number, params: Record<string, string>, title = `#${scriptId}`) {
    const state = stateOf(scriptId);
    // 每次运行各一个 Channel 与合帧缓冲，并发时输出不会串到别的脚本上
    const pending: Record<ScriptRunEvent["stream"], string> = { stdout: "", stderr: "" };
    let flushTimer: ReturnType<typeof setTimeout> | undefined;
    const flush = () => {
      flushTimer = undefined;
      if (pending.stdout) {
        state.liveStdout = tail(state.liveStdout + pending.stdout, PREVIEW_TAIL_CHARS);
        pending.stdout = "";
      }
      if (pending.stderr) {
        state.liveStderr = tail(state.liveStderr + pending.stderr, PREVIEW_TAIL_CHARS);
        pending.stderr = "";
      }
    };
    const channel = new Channel<ScriptRunEvent>();
    /** 每段输出先攒着，按 FLUSH_INTERVAL_MS 合成一帧再写进响应式状态 */
    channel.onmessage = (event) => {
      pending[event.stream] += event.data;
      flushTimer ??= setTimeout(flush, FLUSH_INTERVAL_MS);
    };

    state.running = true;
    state.startedAt = Date.now();
    now.value = state.startedAt;
    state.liveStdout = "";
    state.liveStderr = "";
    startTicker();

    try {
      const result = await runScript({ scriptId, params }, channel);
      state.result = result;
      remember({
        id: `script:${scriptId}`,
        title,
        status: result.status,
        durationMs: result.durationMs,
        exitCode: result.exitCode,
        detail: result.runId,
      });
      return result;
    } finally {
      if (flushTimer !== undefined) clearTimeout(flushTimer);
      flush();
      state.running = false;
      state.startedAt = null;
      finishedSeq.value += 1;
      if (runningIds.value.length === 0) stopTicker();
    }
  }

  async function cancel(scriptId: number) {
    await cancelScriptRun(scriptId);
  }

  /** 会话销毁时用：取消这个工具名下所有在跑的脚本 */
  async function cancelAll() {
    await Promise.all(runningIds.value.map((scriptId) => cancelScriptRun(scriptId)));
  }

  /** 本次运行期间跑完的脚本，新的在前。活动面板、启动器与系统通知从这里取；
   *  长期的记录在各脚本的运行历史里。 */
  const recent = ref<FinishedTask[]>([]);

  function remember(task: FinishedTask) {
    recent.value = [task, ...recent.value].slice(0, RECENT_LIMIT);
  }

  function clearLog(scriptId: number) {
    const state = stateOf(scriptId);
    state.result = null;
    state.liveStdout = "";
    state.liveStderr = "";
  }

  async function loadHistory(scriptId: number) {
    // 换了脚本先清空：旧脚本的历史不该在新脚本名下多留一刻
    if (historyScriptId.value !== scriptId) {
      history.value = [];
      historyLoaded.value = false;
    }
    historyScriptId.value = scriptId;
    try {
      const rows = await listScriptRuns(scriptId);
      // 请求期间又切了脚本：这份结果作废
      if (historyScriptId.value !== scriptId) return;
      history.value = rows;
    } finally {
      // 失败也要置位：错误由调用方报，面板不能一直停在「加载中」
      if (historyScriptId.value === scriptId) historyLoaded.value = true;
    }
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
    stateOf,
    isRunning,
    elapsedOf,
    running,
    runningIds,
    finishedSeq,
    recent,
    history,
    historyScriptId,
    historyLoaded,
    run,
    cancel,
    cancelAll,
    clearLog,
    loadHistory,
    removeHistory,
    clearHistory,
  };
});
