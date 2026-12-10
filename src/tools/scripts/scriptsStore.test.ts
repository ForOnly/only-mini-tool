import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ScriptDto, ScriptParamDef, ScriptSummary, ScriptVenvSummary } from "@/api/types";

const api = vi.hoisted(() => ({
  listScripts: vi.fn(),
  createScript: vi.fn(),
  deleteScript: vi.fn(),
  renameScript: vi.fn(),
  listScriptVenvs: vi.fn(),
  createScriptVenv: vi.fn(),
  getScript: vi.fn(),
  updateScript: vi.fn(),
}));

const message = vi.hoisted(() => ({ warning: vi.fn(), report: vi.fn() }));

vi.mock("@/api/scripts", () => api);
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => message }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: "main" }) }));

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

const { useScriptsStore } = await import("./scriptsStore");

function summary(id: number, name: string): ScriptSummary {
  return { id, name, description: "", updatedAt: "2026-12-04 00:00:00" };
}

function dto(overrides: Partial<ScriptDto> = {}): ScriptDto {
  return {
    id: 1,
    name: "demo",
    description: "",
    body: "print(1)",
    env: {},
    paramsSchema: [],
    createdAt: "",
    updatedAt: "",
    ...overrides,
  };
}

function schemaParam(key: string): ScriptParamDef {
  return { key, label: key, type: "string", required: false, options: [], passAs: "env" };
}

const storage = new Map<string, string>();

describe("scriptsStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    storage.clear();
    for (const mock of Object.values(api)) mock.mockReset();
    message.warning.mockReset();
    message.report.mockReset();
    remote.onAppEvent.mockClear();
    remote.handlers.length = 0;
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => void storage.set(key, value),
      removeItem: (key: string) => void storage.delete(key),
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("刷新列表时订阅一次远端事件；别处的改动触发刷新，本窗口的不触发", async () => {
    const store = useScriptsStore();
    api.listScripts.mockResolvedValue([summary(1, "a")]);
    await store.refreshList();
    await store.refreshList();
    expect(remote.onAppEvent).toHaveBeenCalledTimes(1);
    expect(store.listLoaded).toBe(true);

    api.listScripts.mockClear();
    for (const handler of [...remote.handlers]) {
      handler({ scriptId: 1, origin: "main" });
    }
    expect(api.listScripts).not.toHaveBeenCalled();

    api.listScripts.mockResolvedValue([summary(2, "b"), summary(1, "a")]);
    for (const handler of [...remote.handlers]) {
      handler({ scriptId: 1, origin: "editor-script-1" });
    }
    await vi.waitFor(() => expect(store.list.map((s) => s.id)).toEqual([2, 1]));
  });

  it("参数值：没存过为空，存过则读回，损坏时重置并提示", () => {
    const store = useScriptsStore();
    store.loadParamValues(1);
    expect(store.paramValues).toEqual({});

    storage.set("scripts.params.2", JSON.stringify({ limit: "10" }));
    store.loadParamValues(2);
    expect(store.paramValues).toEqual({ limit: "10" });

    storage.set("scripts.params.3", "{not json");
    store.loadParamValues(3);
    expect(store.paramValues).toEqual({});
    expect(message.warning).toHaveBeenCalledTimes(1);

    // 能解析但不是对象，同样按损坏处理
    storage.set("scripts.params.4", "[1, 2]");
    store.loadParamValues(4);
    expect(store.paramValues).toEqual({});
    expect(message.warning).toHaveBeenCalledTimes(2);
  });

  it("改参数值即时落本地存储；整体回填替换全部参数值", () => {
    const store = useScriptsStore();
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    store.setParamValue("limit", "10"); // 没有打开的脚本：不持久化
    expect(storage.size).toBe(0);
    expect(store.paramValues).toEqual({ limit: "10" });

    const doc = store.openEditor(7);
    return doc.then(() => {
      store.setParamValue("limit", "10");
      expect(storage.get("scripts.params.7")).toBe(JSON.stringify({ limit: "10" }));
      store.setParamValues({ debug: "true" });
      expect(store.paramValues).toEqual({ debug: "true" });
      expect(storage.get("scripts.params.7")).toBe(JSON.stringify({ debug: "true" }));
    });
  });

  it("打开脚本时按 schema 补默认值", async () => {
    const schema: ScriptParamDef[] = [
      {
        key: "limit",
        label: "limit",
        type: "number",
        required: false,
        default: "5",
        options: [],
        passAs: "env",
      },
      {
        key: "debug",
        label: "debug",
        type: "boolean",
        required: false,
        options: [],
        passAs: "env",
      },
      { key: "name", label: "name", type: "string", required: false, options: [], passAs: "env" },
    ];
    storage.set("scripts.params.1", JSON.stringify({ name: "kept" }));
    api.getScript.mockResolvedValue(dto({ paramsSchema: schema }));

    const store = useScriptsStore();
    await store.openEditor(1);
    expect(store.paramValues).toEqual({ name: "kept", limit: "5", debug: "false" });
  });

  it("参数从 schema 里删掉后清掉它的值，再添同名参数不带回旧值", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    store.setParamValues({ limit: "10", debug: "true" });

    store.pruneParamValues([schemaParam("limit")]);
    expect(store.paramValues).toEqual({ limit: "10" });
    expect(storage.get("scripts.params.7")).toBe(JSON.stringify({ limit: "10" }));
  });

  it("创建 venv 后刷新列表；失败时复位创建中状态", async () => {
    const store = useScriptsStore();
    const dev: ScriptVenvSummary = {
      name: "dev",
      pythonPath: "/venvs/dev/python",
      pythonVersion: "3.12.1",
      workspace: false,
    };
    api.listScriptVenvs.mockResolvedValue([dev]);
    api.createScriptVenv.mockResolvedValue(undefined);

    await store.createVenv("dev");
    expect(store.venvs).toEqual([dev]);
    expect(store.venvsLoaded).toBe(true);
    expect(store.creatingVenv).toBe(false);

    api.createScriptVenv.mockRejectedValue({ code: "scripts.venv_busy", message: "" });
    await expect(store.createVenv("dev2")).rejects.toMatchObject({ code: "scripts.venv_busy" });
    expect(store.creatingVenv).toBe(false);
    expect(store.venvs).toEqual([dev]);
  });
});
