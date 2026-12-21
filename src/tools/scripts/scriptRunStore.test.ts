import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ScriptRunEvent, ScriptRunRecord, ScriptRunResult } from "@/api/types";

const api = vi.hoisted(() => ({
  runScript: vi.fn(),
  cancelScriptRun: vi.fn(),
  listScriptRuns: vi.fn(),
  deleteScriptRun: vi.fn(),
  clearScriptRuns: vi.fn(),
}));

vi.mock("@/api/scripts", () => api);
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage?: (event: unknown) => void;
  },
}));

const { PREVIEW_TAIL_CHARS, useScriptRunStore } = await import("./scriptRunStore");

function result(overrides: Partial<ScriptRunResult> = {}): ScriptRunResult {
  return {
    runId: "run-1",
    exitCode: 0,
    status: "completed",
    durationMs: 1200,
    stdout: "done",
    stderr: "",
    command: "python demo.py",
    ...overrides,
  };
}

function record(id: number, scriptId: number): ScriptRunRecord {
  return {
    id,
    scriptId,
    startedAt: "2026-12-04 06:00:00",
    durationMs: 1000,
    status: "completed",
    exitCode: 0,
    runtimeRef: "dev",
    command: "python demo.py",
    params: { limit: "10" },
    hasOutput: false,
  };
}

interface RunControl {
  emit: (event: ScriptRunEvent) => void;
  finish: (value: ScriptRunResult) => void;
  fail: (reason: unknown) => void;
}

/** 接管 run_script：每次调用拿到一个 Channel，由测试推送输出，结束时机也由测试决定 */
function captureRuns() {
  const controls: RunControl[] = [];
  api.runScript.mockImplementation(
    (_payload: unknown, channel: { onmessage: (event: ScriptRunEvent) => void }) =>
      new Promise<ScriptRunResult>((resolve, reject) => {
        controls.push({
          emit: (event) => channel.onmessage(event),
          finish: resolve,
          fail: reject,
        });
      }),
  );
  // run_script 被调用后才能取到，按调用顺序编号
  return (index: number) => controls[index];
}

describe("scriptRunStore", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    setActivePinia(createPinia());
    for (const mock of Object.values(api)) mock.mockReset();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("过程输出按帧合并进预览，结束后结果落地、运行态复位", async () => {
    const store = useScriptRunStore();
    const at = captureRuns();
    const running = store.run(1, { limit: "10" });

    expect(api.runScript).toHaveBeenCalledWith(
      { scriptId: 1, params: { limit: "10" } },
      expect.anything(),
    );
    expect(store.isRunning(1)).toBe(true);
    expect(store.running).toBe(true);
    expect(store.runningIds).toEqual([1]);

    at(0).emit({ stream: "stdout", data: "a" });
    at(0).emit({ stream: "stdout", data: "b" });
    at(0).emit({ stream: "stderr", data: "e" });
    expect(store.stateOf(1).liveStdout).toBe(""); // 未到合帧间隔
    await vi.advanceTimersByTimeAsync(30);
    expect(store.stateOf(1).liveStdout).toBe("ab");
    expect(store.stateOf(1).liveStderr).toBe("e");

    const done = result({ stdout: "ab", stderr: "e" });
    at(0).finish(done);
    await expect(running).resolves.toBe(done);
    expect(store.isRunning(1)).toBe(false);
    expect(store.running).toBe(false);
    expect(store.stateOf(1).result).toEqual(done);
  });

  it("不同脚本可以同时运行，输出各归各的", async () => {
    const store = useScriptRunStore();
    const at = captureRuns();
    const first = store.run(1, {});
    const second = store.run(2, {});
    expect(api.runScript).toHaveBeenLastCalledWith({ scriptId: 2, params: {} }, expect.anything());
    expect(store.runningIds).toEqual([1, 2]);

    at(0).emit({ stream: "stdout", data: "one" });
    at(1).emit({ stream: "stdout", data: "two" });
    at(1).emit({ stream: "stderr", data: "err" });
    await vi.advanceTimersByTimeAsync(30);
    expect(store.stateOf(1).liveStdout).toBe("one");
    expect(store.stateOf(1).liveStderr).toBe("");
    expect(store.stateOf(2).liveStdout).toBe("two");
    expect(store.stateOf(2).liveStderr).toBe("err");

    // 先结束的那一个不影响另一个的运行态
    const firstDone = result({ runId: "run-a", stdout: "one" });
    at(0).finish(firstDone);
    await expect(first).resolves.toBe(firstDone);
    expect(store.isRunning(1)).toBe(false);
    expect(store.isRunning(2)).toBe(true);
    expect(store.running).toBe(true);
    expect(store.runningIds).toEqual([2]);

    at(1).finish(result({ runId: "run-b" }));
    await second;
    expect(store.running).toBe(false);
    expect(store.runningIds).toEqual([]);
  });

  it("预览每路只留最近一段", async () => {
    const store = useScriptRunStore();
    const at = captureRuns();
    const running = store.run(1, {});
    const size = PREVIEW_TAIL_CHARS + 5000;
    at(0).emit({ stream: "stdout", data: "x".repeat(size) });
    await vi.advanceTimersByTimeAsync(30);
    expect(store.stateOf(1).liveStdout.length).toBe(PREVIEW_TAIL_CHARS);
    at(0).finish(result());
    await running;
  });

  it("结束时还没到合帧间隔的残余输出也会落到预览", async () => {
    const store = useScriptRunStore();
    const at = captureRuns();
    const running = store.run(1, {});
    at(0).emit({ stream: "stdout", data: "z" });
    at(0).finish(result());
    await running;
    expect(store.stateOf(1).liveStdout).toBe("z");
  });

  it("运行中按秒计时，结束后清零；没在跑的脚本没有用时", async () => {
    const store = useScriptRunStore();
    expect(store.elapsedOf(7)).toBeNull();
    const at = captureRuns();
    const running = store.run(1, {});
    await vi.advanceTimersByTimeAsync(2000);
    expect(store.elapsedOf(1)).toBe(2);
    at(0).finish(result());
    await running;
    expect(store.elapsedOf(1)).toBeNull();
  });

  it("启动失败（如参数校验）时复位运行态，上一次的结果保留", async () => {
    const store = useScriptRunStore();
    const at = captureRuns();
    const firstRun = store.run(1, {});
    at(0).finish(result());
    await firstRun;

    const secondRun = store.run(1, {});
    at(1).fail({ code: "scripts.param_not_number", message: "n" });
    await expect(secondRun).rejects.toMatchObject({ code: "scripts.param_not_number" });
    expect(store.isRunning(1)).toBe(false);
    expect(store.running).toBe(false);
    expect(store.stateOf(1).result).toEqual(result());
  });

  it("清空日志同时清掉预览", async () => {
    const store = useScriptRunStore();
    const at = captureRuns();
    const running = store.run(1, {});
    at(0).emit({ stream: "stderr", data: "e" });
    at(0).finish(result());
    await running;
    store.clearLog(1);
    expect(store.stateOf(1).result).toBeNull();
    expect(store.stateOf(1).liveStderr).toBe("");
  });

  it("取消按脚本发命令；全部取消只管在跑的那些", async () => {
    api.cancelScriptRun.mockResolvedValue(undefined);
    const store = useScriptRunStore();
    await store.cancel(3);
    expect(api.cancelScriptRun).toHaveBeenCalledWith(3);

    const at = captureRuns();
    const first = store.run(1, {});
    const second = store.run(2, {});
    await store.cancelAll();
    expect(api.cancelScriptRun).toHaveBeenCalledWith(1);
    expect(api.cancelScriptRun).toHaveBeenCalledWith(2);
    at(0).finish(result());
    at(1).finish(result());
    await Promise.all([first, second]);
  });

  it("历史按脚本加载，迟到的旧脚本响应作废", async () => {
    const store = useScriptRunStore();
    let resolveOld!: (rows: ScriptRunRecord[]) => void;
    api.listScriptRuns.mockImplementation((scriptId: number) =>
      scriptId === 1
        ? new Promise<ScriptRunRecord[]>((resolve) => (resolveOld = resolve))
        : Promise.resolve([record(21, 2)]),
    );

    const oldLoad = store.loadHistory(1);
    expect(store.historyLoaded).toBe(false);
    await store.loadHistory(2);
    expect(store.historyScriptId).toBe(2);
    expect(store.history).toEqual([record(21, 2)]);
    expect(store.historyLoaded).toBe(true);

    resolveOld([record(11, 1)]);
    await oldLoad;
    expect(store.history).toEqual([record(21, 2)]);
  });

  it("删除与清空历史后本地列表同步", async () => {
    const store = useScriptRunStore();
    api.listScriptRuns.mockResolvedValue([record(12, 1), record(11, 1)]);
    api.deleteScriptRun.mockResolvedValue(undefined);
    api.clearScriptRuns.mockResolvedValue(undefined);
    await store.loadHistory(1);

    await store.removeHistory(12);
    expect(api.deleteScriptRun).toHaveBeenCalledWith(12);
    expect(store.history.map((r) => r.id)).toEqual([11]);

    await store.clearHistory();
    expect(api.clearScriptRuns).toHaveBeenCalledWith(1);
    expect(store.history).toEqual([]);
  });
});
