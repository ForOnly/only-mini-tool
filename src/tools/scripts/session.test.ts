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

const { scriptCloseReasons } = await import("./session");
const { useScriptDocStore } = await import("./scriptDocStore");
const { useScriptRunStore } = await import("./scriptRunStore");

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
