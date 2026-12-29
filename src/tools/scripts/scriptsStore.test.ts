import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type {
  LanguageDef,
  RuntimeDto,
  ScriptDto,
  ScriptParamDef,
  ScriptSummary,
} from "@/api/types";

const api = vi.hoisted(() => ({
  listScripts: vi.fn(),
  createScript: vi.fn(),
  deleteScript: vi.fn(),
  renameScript: vi.fn(),
  setScriptPinned: vi.fn(),
  duplicateScript: vi.fn(),
  importScriptFile: vi.fn(),
  listLanguages: vi.fn(),
  listRuntimes: vi.fn(),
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
const { useScriptDocStore } = await import("./scriptDocStore");

function summary(id: number, name: string, overrides: Partial<ScriptSummary> = {}): ScriptSummary {
  return {
    id,
    name,
    description: "",
    languageId: "python",
    pinned: false,
    updatedAt: "2026-12-04 00:00:00",
    ...overrides,
  };
}

function dto(overrides: Partial<ScriptDto> = {}): ScriptDto {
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

function language(id: string): LanguageDef {
  return {
    id,
    label: id,
    builtIn: false,
    extension: "txt",
    lineEndings: "preserve",
    bom: false,
    prelude: "",
    launch: "argv",
    defaultProgram: "",
    defaultArgs: "",
    env: {},
    paramsModule: "none",
    formatter: "none",
    probe: "",
    editorLanguage: "",
  };
}

function runtime(id: number, name: string, languageId: string): RuntimeDto {
  return { id, name, languageId, program: "prog", args: [], isDefault: false, createdAt: "" };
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

  it("secret 的值只留在内存里：不写进本地存储，历史回填也不冲掉它", async () => {
    const token: ScriptParamDef = { ...schemaParam("token"), type: "secret" };
    api.getScript.mockResolvedValue(dto({ id: 7, paramsSchema: [schemaParam("name"), token] }));
    const store = useScriptsStore();
    await store.openEditor(7);

    store.setParamValue("name", "hi");
    store.setParamValue("token", "s3cr3t");
    const stored = () => JSON.parse(storage.get("scripts.params.7") ?? "{}");
    expect(stored()).toEqual({ name: "hi" });

    store.setParamValues({ name: "hello" });
    expect(store.paramValues).toEqual({ name: "hello", token: "s3cr3t" });
    expect(stored()).toEqual({ name: "hello" });
  });

  it("参数改成 secret 后，之前存下的值从本地存储里去掉，输入框里还在", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    store.setParamValue("token", "s3cr3t");
    expect(JSON.parse(storage.get("scripts.params.7") ?? "{}")).toEqual({ token: "s3cr3t" });

    // 编辑页先换掉草稿里的 schema，再让 store 清理
    const secret = { ...schemaParam("token"), type: "secret" } satisfies ScriptParamDef;
    const doc = useScriptDocStore();
    if (doc.draft) doc.draft.paramsSchema = [secret];
    store.pruneParamValues([secret]);
    expect(JSON.parse(storage.get("scripts.params.7") ?? "{}")).toEqual({});
    expect(store.paramValues).toEqual({ token: "s3cr3t" });
  });

  it("语言与运行时列表各自刷新；按 id 查语言", async () => {
    const store = useScriptsStore();
    const python = language("python");
    const cpython = runtime(1, "CPython", "python");
    api.listLanguages.mockResolvedValue([python]);
    api.listRuntimes.mockResolvedValue([cpython]);

    await store.refreshLanguages();
    await store.refreshRuntimes();
    expect(store.languages).toEqual([python]);
    expect(store.languagesLoaded).toBe(true);
    expect(store.runtimes).toEqual([cpython]);
    expect(store.runtimesLoaded).toBe(true);
    // store 里的对象是响应式代理，比内容不比引用
    expect(store.languageOf("python")).toEqual(python);
    expect(store.languageOf("python")).toBe(store.languages[0]);
    expect(store.languageOf("nope")).toBeUndefined();
  });

  it("新建脚本按语言取模板正文，并带上语言 id；新建的进编辑模式", async () => {
    const store = useScriptsStore();
    api.listScripts.mockResolvedValue([]);
    // 创建与随后的加载都按请求里的语言回一份文档
    api.createScript.mockImplementation(async (payload: { languageId: string }) =>
      dto({ id: 9, languageId: payload.languageId }),
    );
    api.getScript.mockResolvedValue(dto({ id: 9 }));

    await expect(store.createNew("deploy", "bash", "env")).resolves.toMatchObject({ landed: 9 });
    expect(api.createScript).toHaveBeenCalledWith({
      name: "deploy",
      description: "",
      body: expect.stringContaining("PARAM_LIMIT"),
      languageId: "bash",
      paramsSchema: [],
    });
    expect(storage.get("scripts.mode.9")).toBe("edit");

    // 自定义语言没有模板：空白就是空正文
    await store.createNew("x", "mylang");
    expect(api.createScript).toHaveBeenLastCalledWith({
      name: "x",
      description: "",
      body: "",
      languageId: "mylang",
      paramsSchema: [],
    });
  });

  it("示例模板：正文、描述与参数定义一起建", async () => {
    const store = useScriptsStore();
    api.listScripts.mockResolvedValue([]);
    api.createScript.mockResolvedValue(dto({ id: 9 }));
    api.getScript.mockResolvedValue(dto({ id: 9 }));

    await store.createNew("my tool", "python", "example");
    const payload = api.createScript.mock.calls[0][0];
    expect(payload.body).toContain("params.dir");
    expect(payload.description).not.toBe("");
    expect(payload.paramsSchema.map((def: ScriptParamDef) => def.key)).toEqual([
      "dir",
      "count",
      "unit",
    ]);
    expect(payload.paramsSchema[0]).toMatchObject({
      type: "path",
      pathMode: "dir",
      required: true,
    });

    // 自定义语言没有示例：与空白一样
    await store.createNew("y", "mylang", "example");
    expect(api.createScript).toHaveBeenLastCalledWith({
      name: "y",
      description: "",
      body: "",
      languageId: "mylang",
      paramsSchema: [],
    });
  });

  it("搜索按名称、描述与语言过滤，不分大小写；清空搜索词回到全部", async () => {
    const store = useScriptsStore();
    api.listLanguages.mockResolvedValue([language("python"), language("mylang")]);
    await store.refreshLanguages();
    api.listScripts.mockResolvedValue([
      summary(1, "Deploy", { description: "发布到测试环境" }),
      summary(2, "cleanup", { description: "remove temp files", languageId: "mylang" }),
      summary(3, "报告"),
    ]);
    await store.refreshList();
    const ids = () => store.filteredList.map((item) => item.id);
    expect(ids()).toEqual([1, 2, 3]);

    store.query = "DEP";
    expect(ids()).toEqual([1]);
    store.query = "temp";
    expect(ids()).toEqual([2]);
    // 名称和描述里都没有，只在语言上命中（标识 / 显示名 / 扩展名）
    store.query = "pyth";
    expect(ids()).toEqual([1, 3]);
    store.query = "报告";
    expect(ids()).toEqual([3]);
    store.query = "nothing";
    expect(ids()).toEqual([]);
    store.query = "  ";
    expect(ids()).toEqual([1, 2, 3]);
  });

  it("固定按当前状态取反并刷新列表；复制副本、导入后也刷新", async () => {
    const store = useScriptsStore();
    api.listScripts.mockResolvedValue([summary(1, "a", { pinned: true }), summary(2, "b")]);
    await store.refreshList();
    api.setScriptPinned.mockResolvedValue(dto());

    await store.togglePin(1);
    expect(api.setScriptPinned).toHaveBeenLastCalledWith(1, false);
    await store.togglePin(2);
    expect(api.setScriptPinned).toHaveBeenLastCalledWith(2, true);
    expect(api.listScripts).toHaveBeenCalledTimes(3);

    api.duplicateScript.mockResolvedValue(dto({ id: 5, name: "a (2)" }));
    await expect(store.duplicate(1)).resolves.toMatchObject({ id: 5 });
    api.importScriptFile.mockResolvedValue(dto({ id: 6 }));
    await store.importFile("D:/x.json");
    await store.importFile("D:/notes.xyz", "python");
    expect(api.importScriptFile).toHaveBeenNthCalledWith(1, "D:/x.json", undefined);
    expect(api.importScriptFile).toHaveBeenNthCalledWith(2, "D:/notes.xyz", "python");
    expect(api.listScripts).toHaveBeenCalledTimes(6);
  });

  it("列表上的「运行」：先加载文档并登记要跑的脚本，编辑页取走后清掉", async () => {
    api.getScript.mockResolvedValue(dto({ id: 4 }));
    const store = useScriptsStore();
    await store.requestRun(4);
    expect(api.getScript).toHaveBeenCalledWith(4);
    expect(store.takeRunRequest(3)).toBe(false);
    expect(store.takeRunRequest(4)).toBe(true);
    expect(store.takeRunRequest(4)).toBe(false);
  });

  it("正在编辑的就是这个脚本、还有没保存的改动：再打开它不重新加载，改动留着", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    const doc = useScriptDocStore();
    if (doc.draft) doc.draft.name = "改了一半";
    expect(doc.dirty).toBe(true);

    api.getScript.mockClear();
    await store.requestRun(7);
    expect(api.getScript).not.toHaveBeenCalled();
    expect(doc.draft?.name).toBe("改了一半");
    expect(store.takeRunRequest(7)).toBe(true);
  });

  it("同一个脚本没有未保存的改动时，再打开照样重新加载", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);

    api.getScript.mockClear();
    await store.openEditor(7);
    expect(api.getScript).toHaveBeenCalledWith(7);
  });

  it("同一个脚本再打开时不重读参数值：secret 只在内存里，重读会把它清掉", async () => {
    const token: ScriptParamDef = { ...schemaParam("token"), type: "secret" };
    api.getScript.mockResolvedValue(dto({ id: 7, paramsSchema: [token] }));
    const store = useScriptsStore();
    await store.openEditor(7);
    store.setParamValue("token", "s3cr3t");

    await store.openEditor(7);
    expect(store.paramValues.token).toBe("s3cr3t");
  });

  it("每次落到运行模式的请求都推一次序号：页面开着时靠它接到", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    expect(store.requestSeq).toBe(0);

    await store.requestRun(7);
    expect(store.requestSeq).toBe(1);
    await store.requestFocus(7);
    expect(store.requestSeq).toBe(2);
  });

  it("打开请求排队处理：后一个等前一个加载完再开始，文档跟着最后一次请求走", async () => {
    let finish!: (dto: ScriptDto) => void;
    api.getScript.mockResolvedValue(dto({ id: 8 }));
    api.getScript.mockImplementationOnce(() => new Promise<ScriptDto>((r) => (finish = r)));
    const store = useScriptsStore();
    const first = store.requestRun(7);
    const second = store.requestFocus(8, "run-1");
    await vi.waitFor(() => expect(api.getScript).toHaveBeenCalledTimes(1));
    // 第一个还没回来，第二个不去加载
    expect(api.getScript).toHaveBeenCalledTimes(1);

    finish(dto({ id: 7 }));
    await first;
    // 前一个登记完，后一个才开始加载
    expect(store.takeRunRequest(7)).toBe(true);
    expect(api.getScript).toHaveBeenLastCalledWith(8);
    await second;
    expect(store.takeFocusRequest(8)).toMatchObject({ runId: "run-1" });
    expect(useScriptDocStore().draft?.id).toBe(8);
  });

  it("上一个打开失败不卡住后面的请求", async () => {
    api.getScript.mockResolvedValue(dto({ id: 8 }));
    api.getScript.mockRejectedValueOnce(new Error("boom"));
    const store = useScriptsStore();
    await expect(store.openEditor(7)).rejects.toThrow("boom");
    await expect(store.openEditor(8)).resolves.toBe(8);
    expect(useScriptDocStore().draft?.id).toBe(8);
  });

  it("编辑页里压着别的脚本的未保存改动：打开另一个脚本时不动它，提示一次，返回那一稿", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    const doc = useScriptDocStore();
    if (doc.draft) doc.draft.name = "改了一半";

    api.getScript.mockClear();
    await expect(store.openEditor(8)).resolves.toBe(7);
    expect(api.getScript).not.toHaveBeenCalled();
    expect(doc.draft?.name).toBe("改了一半");
    expect(message.warning).toHaveBeenCalledTimes(1);
    expect(message.warning.mock.calls[0][0]).toContain("改了一半");
  });

  it("打开的就是那一稿时不拦：返回它的 id，不提示", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    const doc = useScriptDocStore();
    if (doc.draft) doc.draft.name = "改了一半";

    await expect(store.openEditor(7)).resolves.toBe(7);
    expect(message.warning).not.toHaveBeenCalled();
  });

  it("被别的脚本的未保存改动拦下时，运行与聚焦请求都不登记，序号不推", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    const doc = useScriptDocStore();
    if (doc.draft) doc.draft.name = "改了一半";
    expect(store.requestSeq).toBe(0);

    await expect(store.requestRun(8)).resolves.toBe(7);
    await expect(store.requestFocus(8, "run-1")).resolves.toBe(7);
    expect(store.takeRunRequest(8)).toBe(false);
    expect(store.takeFocusRequest(8)).toBeNull();
    expect(store.takeFocusRequest(7)).toBeNull();
    expect(store.requestSeq).toBe(0);
    expect(message.warning).toHaveBeenCalledTimes(2);
  });

  it("上一稿的未保存改动处理掉之后，别的脚本照常打开", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    const doc = useScriptDocStore();
    doc.discard();
    expect(doc.dirty).toBe(false);

    api.getScript.mockResolvedValue(dto({ id: 8 }));
    await expect(store.requestFocus(8)).resolves.toBe(8);
    expect(store.takeFocusRequest(8)).not.toBeNull();
    expect(message.warning).not.toHaveBeenCalled();
  });

  it("另一稿未保存时新建：脚本照常建出来、只是不打开，带回的是那一稿，只提示一次", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    const doc = useScriptDocStore();
    if (doc.draft) doc.draft.name = "改了一半";

    api.listScripts.mockResolvedValue([]);
    api.createScript.mockResolvedValue(dto({ id: 9 }));
    await expect(store.createNew("x", "python")).resolves.toEqual({
      dto: dto({ id: 9 }),
      landed: 7,
    });
    expect(api.createScript).toHaveBeenCalledTimes(1);
    expect(doc.draft?.name).toBe("改了一半");
    expect(message.warning).toHaveBeenCalledTimes(1);
  });

  it("删除脚本时清掉它的参数值与记住的模式", async () => {
    api.getScript.mockResolvedValue(dto({ id: 7 }));
    const store = useScriptsStore();
    await store.openEditor(7);
    store.setParamValue("limit", "10");
    storage.set("scripts.mode.7", "edit");
    api.deleteScript.mockResolvedValue(undefined);
    api.listScripts.mockResolvedValue([]);
    await store.remove(7);
    expect(storage.has("scripts.params.7")).toBe(false);
    expect(storage.has("scripts.mode.7")).toBe(false);
  });
});
