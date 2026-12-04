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
    venvRef: "dev",
    command: "python demo.py",
    params: { limit: "10" },
  };
}

/** 接管 run_script：拿到 Channel 后由测试推送输出，结束时机也由测试决定 */
function captureRun() {
  let emit!: (event: ScriptRunEvent) => void;
  let finish!: (value: ScriptRunResult) => void;
  let fail!: (reason: unknown) => void;
  api.runScript.mockImplementation(
    (_payload: unknown, channel: { onmessage: (event: ScriptRunEvent) => void }) =>
      new Promise<ScriptRunResult>((resolve, reject) => {
        emit = (event) => channel.onmessage(event);
        finish = resolve;
        fail = reject;
      }),
  );
  // 包一层：captureRun 返回时 run_script 还没被调用，不能直接取值
  return {
    emit: (event: ScriptRunEvent) => emit(event),
    finish: (value: ScriptRunResult) => finish(value),
    fail: (reason: unknown) => fail(reason),
  };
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
    const io = captureRun();
    const running = store.run(1, { limit: "10" });

    expect(api.runScript).toHaveBeenCalledWith(
      { scriptId: 1, params: { limit: "10" } },
      expect.anything(),
    );
    expect(store.running).toBe(true);

    io.emit({ stream: "stdout", data: "a" });
    io.emit({ stream: "stdout", data: "b" });
    io.emit({ stream: "stderr", data: "e" });
    expect(store.liveStdout).toBe(""); // 未到合帧间隔
    await vi.advanceTimersByTimeAsync(30);
    expect(store.liveStdout).toBe("ab");
    expect(store.liveStderr).toBe("e");

    const done = result({ stdout: "ab", stderr: "e" });
    io.finish(done);
    await expect(running).resolves.toBe(done);
    expect(store.running).toBe(false);
    expect(store.lastRun).toEqual({ scriptId: 1, result: done });
  });

  it("预览每路只留最近一段", async () => {
    const store = useScriptRunStore();
    const io = captureRun();
    const running = store.run(1, {});
    const size = PREVIEW_TAIL_CHARS + 5000;
    io.emit({ stream: "stdout", data: "x".repeat(size) });
    await vi.advanceTimersByTimeAsync(30);
    expect(store.liveStdout.length).toBe(PREVIEW_TAIL_CHARS);
    io.finish(result());
    await running;
  });

  it("结束时还没到合帧间隔的残余输出也会落到预览", async () => {
    const store = useScriptRunStore();
    const io = captureRun();
    const running = store.run(1, {});
    io.emit({ stream: "stdout", data: "z" });
    io.finish(result());
    await running;
    expect(store.liveStdout).toBe("z");
  });

  it("运行中按秒计时，结束后清零", async () => {
    const store = useScriptRunStore();
    const io = captureRun();
    const running = store.run(1, {});
    await vi.advanceTimersByTimeAsync(2000);
    expect(store.elapsedSecs).toBe(2);
    io.finish(result());
    await running;
    expect(store.elapsedSecs).toBeNull();
  });

  it("启动失败（如参数校验）时复位运行态，上一次的结果保留", async () => {
    const store = useScriptRunStore();
    const first = captureRun();
    const firstRun = store.run(1, {});
    first.finish(result());
    await firstRun;

    const second = captureRun();
    const secondRun = store.run(1, {});
    second.fail({ code: "scripts.param_not_number", message: "n" });
    await expect(secondRun).rejects.toMatchObject({ code: "scripts.param_not_number" });
    expect(store.running).toBe(false);
    expect(store.lastRun?.result).toEqual(result());
  });

  it("清空日志同时清掉预览", async () => {
    const store = useScriptRunStore();
    const io = captureRun();
    const running = store.run(1, {});
    io.emit({ stream: "stderr", data: "e" });
    io.finish(result());
    await running;
    store.clearLog();
    expect(store.lastRun).toBeNull();
    expect(store.liveStderr).toBe("");
  });

  it("取消调用取消命令", async () => {
    api.cancelScriptRun.mockResolvedValue(undefined);
    await useScriptRunStore().cancel();
    expect(api.cancelScriptRun).toHaveBeenCalledTimes(1);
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
