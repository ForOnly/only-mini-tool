import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ScriptDto } from "@/api/types";

// 文案直接返回键名，断言里好认
vi.mock("@/i18n", () => ({ i18n: { global: { t: (key: string) => key } } }));

// 文档 / 运行 store 用到的后端替身
const api = vi.hoisted(() => ({ getScript: vi.fn() }));
vi.mock("@/api/scripts", () => api);
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: "main" }) }));
vi.mock("@/platform/events", () => ({ onAppEvent: async () => () => {} }));

// 消息条用了 window.setTimeout，node 环境里换成替身
const message = vi.hoisted(() => ({ warning: vi.fn(), report: vi.fn() }));
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => message }));

const { scriptCloseReasons, scriptsActivity } = await import("./session");
const { useScriptDocStore } = await import("./scriptDocStore");
const { useScriptRunStore } = await import("./scriptRunStore");
const { useScriptsStore } = await import("./scriptsStore");

const dto: ScriptDto = {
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
};

describe("scriptCloseReasons", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it("没有未保存的草稿也没有运行中的脚本时不提示", () => {
    expect(scriptCloseReasons()).toEqual([]);
  });

  it("未保存的草稿与运行中的脚本各报一条", async () => {
    api.getScript.mockResolvedValue(dto);
    const doc = useScriptDocStore();
    await doc.load(1);
    expect(scriptCloseReasons()).toEqual([]);

    doc.draft!.body = "print(2)";
    useScriptRunStore().stateOf(1).running = true;
    expect(scriptCloseReasons()).toEqual([
      "shell.closeConfirmUnsaved",
      "shell.closeConfirmRunning",
    ]);
  });
});

describe("scriptsActivity.open", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    api.getScript.mockReset();
    message.warning.mockReset();
  });

  it("打开那次的脚本并落到运行模式，带上那次的运行 id", async () => {
    api.getScript.mockResolvedValue(dto);
    const target = await scriptsActivity.open({
      id: "script:1",
      title: "demo",
      status: "running",
      detail: "run-1",
    });
    expect(api.getScript).toHaveBeenCalledWith(1);
    expect(target).toEqual({ name: "page:scripts.editor", params: { scriptId: 1 } });
    expect(useScriptsStore().takeFocusRequest(1)).toMatchObject({ runId: "run-1" });
  });

  it("别的脚本还压着未保存的改动时去的是那一稿的编辑页，不登记聚焦请求", async () => {
    api.getScript.mockResolvedValue(dto);
    const doc = useScriptDocStore();
    await doc.load(1);
    doc.draft!.body = "print(2)";

    const target = await scriptsActivity.open({
      id: "script:2",
      title: "other",
      status: "running",
    });
    expect(target).toEqual({ name: "page:scripts.editor", params: { scriptId: 1 } });
    expect(api.getScript).toHaveBeenCalledTimes(1);
    expect(useScriptsStore().takeFocusRequest(2)).toBeNull();
    expect(message.warning).toHaveBeenCalledTimes(1);
  });
});
