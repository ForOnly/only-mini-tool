import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ScriptDto } from "@/api/types";

// 后端替身：文档 store 只用到读取与更新两个命令
const api = vi.hoisted(() => ({
  getScript: vi.fn(),
  updateScript: vi.fn(),
}));

vi.mock("@/api/scripts", () => api);
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage?: (event: unknown) => void;
  },
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: "main" }) }));

/** 远端事件替身：记下订阅的处理器，测试里手动触发 */
const remote = vi.hoisted(() => {
  const handlers: Array<(payload: { scriptId: number; origin: string }) => void> = [];
  return {
    handlers,
    onAppEvent: vi.fn(
      async (_event: string, handler: (payload: { scriptId: number; origin: string }) => void) => {
        handlers.push(handler);
        return () => {};
      },
    ),
  };
});
vi.mock("@/platform/events", () => ({ onAppEvent: remote.onAppEvent }));

const { snapshotKey, toUpdate, useScriptDocStore } = await import("./scriptDocStore");
const { useScriptRunStore } = await import("./scriptRunStore");

function makeDto(overrides: Partial<ScriptDto> = {}): ScriptDto {
  return {
    id: 1,
    name: "demo",
    description: "",
    body: "print(1)",
    languageId: "python",
    pinned: false,
    env: {},
    paramsSchema: [],
    createdAt: "",
    updatedAt: "",
    ...overrides,
  };
}

describe("snapshotKey", () => {
  it("内容相同的脚本键相同，id 与时间戳不参与", () => {
    const a = makeDto({ id: 1, updatedAt: "2026-01-01" });
    const b = makeDto({ id: 2, updatedAt: "2026-12-31" });
    expect(snapshotKey(b)).toBe(snapshotKey(a));
  });

  it("正文、名称、参数定义任一变化都会改变键", () => {
    const base = snapshotKey(makeDto());
    expect(snapshotKey(makeDto({ body: "print(2)" }))).not.toBe(base);
    expect(snapshotKey(makeDto({ name: "renamed" }))).not.toBe(base);
    expect(snapshotKey(makeDto({ description: "d" }))).not.toBe(base);
  });

  it("语言、运行时绑定、超时覆盖变化会改变键；固定状态不算内容", () => {
    const base = snapshotKey(makeDto());
    expect(snapshotKey(makeDto({ languageId: "bash" }))).not.toBe(base);
    expect(snapshotKey(makeDto({ runtimeId: 3 }))).not.toBe(base);
    expect(snapshotKey(makeDto({ timeoutMs: 5_000 }))).not.toBe(base);
    expect(snapshotKey(makeDto({ pinned: true }))).toBe(base);
  });
});

describe("toUpdate", () => {
  it("空串路径、未绑定的运行时、没设的超时视为未设置；设了的超时原样带上", () => {
    const update = toUpdate(makeDto({ workspacePath: "" }));
    expect(update.workspacePath).toBeUndefined();
    expect(update.runtimeId).toBeUndefined();
    expect(update.timeoutMs).toBeUndefined();
    expect(toUpdate(makeDto({ timeoutMs: 1_500 })).timeoutMs).toBe(1_500);
  });

  it("env 归一化：去掉空键，空值写成空串", () => {
    const update = toUpdate(makeDto({ env: { A: "1", "": "x", B: undefined } }));
    expect(update.env).toEqual({ A: "1", B: "" });
  });
});

describe("scriptDocStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    api.getScript.mockReset();
    api.updateScript.mockReset();
    remote.onAppEvent.mockClear();
    remote.handlers.length = 0;
  });

  it("加载后草稿是基准的副本，改动草稿才算 dirty", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    expect(doc.dirty).toBe(false);
    doc.draft!.body = "print(2)";
    expect(doc.dirty).toBe(true);
    expect(doc.current!.body).toBe("print(1)");
  });

  it("保存按投影发送，无并发编辑时草稿回写为服务端版本", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const saved = makeDto({ body: "print(2)", updatedAt: "t2" });
    api.updateScript.mockResolvedValue(saved);
    const doc = useScriptDocStore();
    await doc.load(1);
    doc.draft!.body = "print(2)";
    await doc.save();
    expect(api.updateScript).toHaveBeenCalledWith(1, toUpdate(saved));
    expect(doc.dirty).toBe(false);
    expect(doc.current!.updatedAt).toBe("t2");
    expect(doc.saving).toBe(false);
  });

  it("保存窗口期的并发编辑不丢，保持 dirty", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    api.updateScript.mockImplementation(async () => {
      doc.draft!.body = "print(3)";
      return makeDto({ body: "print(2)" });
    });
    doc.draft!.body = "print(2)";
    await doc.save();
    expect(doc.current!.body).toBe("print(2)");
    expect(doc.draft!.body).toBe("print(3)");
    expect(doc.dirty).toBe(true);
  });

  it("保存期间切换了脚本，迟到的响应不写进新文档", async () => {
    api.getScript
      .mockResolvedValueOnce(makeDto({ id: 1 }))
      .mockResolvedValueOnce(makeDto({ id: 2, name: "two" }));
    const doc = useScriptDocStore();
    await doc.load(1);
    api.updateScript.mockImplementation(async () => {
      await doc.load(2);
      return makeDto({ id: 1, body: "print(9)" });
    });
    doc.draft!.body = "print(9)";
    await doc.save();
    expect(doc.current!.id).toBe(2);
    expect(doc.draft!.name).toBe("two");
    expect(doc.dirty).toBe(false);
  });

  it("远端改动：无本地改动静默刷新", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    api.getScript.mockResolvedValue(makeDto({ body: "remote" }));
    await doc.syncFromRemote();
    expect(doc.current!.body).toBe("remote");
    expect(doc.draft!.body).toBe("remote");
    expect(doc.pendingRemote).toBeNull();
  });

  it("远端改动：有本地改动则挂起，保留本地后基准换成远端", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    doc.draft!.body = "local";
    api.getScript.mockResolvedValue(makeDto({ body: "remote" }));
    await doc.syncFromRemote();
    expect(doc.pendingRemote?.body).toBe("remote");
    expect(doc.draft!.body).toBe("local");

    doc.keepLocal();
    expect(doc.pendingRemote).toBeNull();
    expect(doc.current!.body).toBe("remote");
    expect(doc.draft!.body).toBe("local");
    expect(doc.dirty).toBe(true);
  });

  it("采用远端后草稿与基准一致", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    doc.draft!.body = "local";
    doc.pendingRemote = makeDto({ body: "remote" });
    doc.useRemote();
    expect(doc.pendingRemote).toBeNull();
    expect(doc.current!.body).toBe("remote");
    expect(doc.draft!.body).toBe("remote");
    expect(doc.dirty).toBe(false);
  });

  it("远端未变化或拉取失败时保持现状", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    doc.draft!.body = "local";
    await doc.syncFromRemote();
    expect(doc.pendingRemote).toBeNull();
    expect(doc.draft!.body).toBe("local");

    api.getScript.mockRejectedValue(new Error("not found"));
    await doc.syncFromRemote();
    expect(doc.pendingRemote).toBeNull();
    expect(doc.draft!.body).toBe("local");
  });

  it("保存进行中不同步远端", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    let finish!: (dto: ScriptDto) => void;
    api.updateScript.mockImplementationOnce(() => new Promise<ScriptDto>((r) => (finish = r)));
    doc.draft!.body = "local";
    const saving = doc.save();
    await doc.syncFromRemote();
    expect(api.getScript).toHaveBeenCalledTimes(1);
    finish(makeDto({ body: "local" }));
    await saving;
  });
});

describe("scriptDocStore 远端订阅", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    api.getScript.mockReset();
    api.updateScript.mockReset();
    remote.onAppEvent.mockClear();
    remote.handlers.length = 0;
  });

  function emitRemote(scriptId: number, origin: string) {
    for (const handler of [...remote.handlers]) {
      handler({ scriptId, origin });
    }
  }

  it("首次加载即订阅，重复加载不重复订阅", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    await doc.load(1);
    expect(remote.onAppEvent).toHaveBeenCalledTimes(1);
  });

  it("只有别的窗口改了当前脚本才拉取", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    api.getScript.mockClear();

    emitRemote(2, "editor-script-2");
    emitRemote(1, "main");
    expect(api.getScript).not.toHaveBeenCalled();

    api.getScript.mockResolvedValue(makeDto({ body: "remote" }));
    emitRemote(1, "editor-script-2");
    await vi.waitFor(() => expect(doc.draft?.body).toBe("remote"));
  });

  it("运行期间到达的远端改动先挂起，运行结束后补同步", async () => {
    api.getScript.mockResolvedValue(makeDto());
    const doc = useScriptDocStore();
    await doc.load(1);
    const run = useScriptRunStore();

    run.stateOf(1).running = true;
    await nextTick();
    api.getScript.mockClear();
    emitRemote(1, "editor-script-2");
    expect(api.getScript).not.toHaveBeenCalled();

    api.getScript.mockResolvedValue(makeDto({ body: "remote" }));
    run.stateOf(1).running = false;
    await nextTick();
    await vi.waitFor(() => expect(doc.draft?.body).toBe("remote"));
  });
});
