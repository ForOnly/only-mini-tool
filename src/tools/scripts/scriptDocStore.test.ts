import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ScriptDto } from "@/api/types";

// 后端替身：文档 store 只用到读取与更新两个命令
const api = vi.hoisted(() => ({
  getScript: vi.fn(),
  updateScript: vi.fn(),
}));

vi.mock("@/api/scripts", () => api);

const { snapshotKey, toUpdate, useScriptDocStore } = await import("./scriptDocStore");

function makeDto(overrides: Partial<ScriptDto> = {}): ScriptDto {
  return {
    id: 1,
    name: "demo",
    description: "",
    language: "python",
    body: "print(1)",
    env: {},
    paramsSchema: [],
    argsTemplate: { before: [], after: [] },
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

  it("未设置的 venv 与空串等价", () => {
    expect(snapshotKey(makeDto({ venvName: "" }))).toBe(snapshotKey(makeDto()));
  });
});

describe("toUpdate", () => {
  it("空串路径视为未设置", () => {
    const update = toUpdate(makeDto({ workspacePath: "", venvName: "" }));
    expect(update.workspacePath).toBeUndefined();
    expect(update.venvName).toBeUndefined();
  });

  it("env 归一化：去掉空键，空值写成空串", () => {
    const update = toUpdate(makeDto({ env: { A: "1", "": "x", B: undefined } }));
    expect(update.env).toEqual({ A: "1", B: "" });
  });

  it("缺失的参数模板补默认", () => {
    const dto = makeDto() as Partial<ScriptDto>;
    delete dto.argsTemplate;
    expect(toUpdate(dto as ScriptDto).argsTemplate).toEqual({ before: [], after: [] });
  });
});

describe("scriptDocStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    api.getScript.mockReset();
    api.updateScript.mockReset();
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
