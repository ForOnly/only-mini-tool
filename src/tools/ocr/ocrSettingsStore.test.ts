import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { OcrSettingsBundle } from "@/api/types";

// 后端替身：配置 store 只用到读写这几个命令
const api = vi.hoisted(() => ({
  getOcrSettings: vi.fn(),
  saveOcrSettings: vi.fn(),
  saveOcrEngineSettings: vi.fn(),
  testOcrEngine: vi.fn(),
}));

vi.mock("@/api/ocr", () => api);

const { useOcrSettingsStore } = await import("./ocrSettingsStore");

const BAIDU_KEY = "ocr.engine.baidu.api_key";
const PADDLE_TOKEN = "ocr.engine.paddle.token";

const bundle: OcrSettingsBundle = {
  activeEngine: "baidu",
  timeoutMs: "8000",
  inspectorPlacement: "right",
  historyEnabled: true,
  historyLimit: 200,
  historyDays: 30,
  screenshotCopy: true,
  engines: [
    {
      id: "baidu",
      fields: [{ name: "api_key", settingKey: BAIDU_KEY, required: true, kind: "password" }],
    },
    {
      id: "paddle",
      fields: [{ name: "token", settingKey: PADDLE_TOKEN, required: true, kind: "password" }],
    },
  ],
  values: { [BAIDU_KEY]: "old-baidu", [PADDLE_TOKEN]: "old-paddle" },
};

describe("ocrSettingsStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    api.getOcrSettings.mockReset().mockResolvedValue(bundle);
    api.saveOcrSettings.mockReset().mockResolvedValue(undefined);
    api.saveOcrEngineSettings.mockReset().mockResolvedValue(undefined);
  });

  it("基线是加载时的快照：改了哪个引擎的字段，它和整页都算有改动", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    expect(store.engineDirty("baidu")).toBe(false);
    expect(store.dirty).toBe(false);

    store.values[BAIDU_KEY] = "new-baidu";
    expect(store.engineDirty("baidu")).toBe(true);
    expect(store.engineDirty("paddle")).toBe(false);
    expect(store.dirty).toBe(true);
  });

  it("单独保存一个引擎：只有它回到已保存", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "new-baidu";
    store.values[PADDLE_TOKEN] = "new-paddle";

    await store.saveEngine("baidu");
    expect(api.saveOcrEngineSettings).toHaveBeenCalledWith({
      engine: "baidu",
      values: { [BAIDU_KEY]: "new-baidu" },
    });
    expect(store.engineDirty("baidu")).toBe(false);
    expect(store.engineDirty("paddle")).toBe(true);
    expect(store.dirty).toBe(true);
  });

  it("页面保存：有改动的引擎一起存，没动的不存", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "new-baidu";
    store.activeEngine = "paddle";

    await store.save();
    expect(api.saveOcrEngineSettings).toHaveBeenCalledTimes(1);
    expect(api.saveOcrEngineSettings).toHaveBeenCalledWith({
      engine: "baidu",
      values: { [BAIDU_KEY]: "new-baidu" },
    });
    expect(api.saveOcrSettings).toHaveBeenCalledTimes(1);
    expect(api.saveOcrSettings.mock.calls[0][0]).toMatchObject({ activeEngine: "paddle" });
    expect(store.dirty).toBe(false);
    expect(store.engineDirty("baidu")).toBe(false);
  });

  it("读过「有改动」之后再整页保存：dirty 要回到已保存", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.timeoutMs = "9000";
    // 先读一次，computed 就把 true 缓存住了；这次保存过程里表单没有别的写入
    expect(store.dirty).toBe(true);

    await store.save();
    expect(store.dirty).toBe(false);
  });

  it("读过「有改动」之后单独保存这个引擎：dirty 同样要回到已保存", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "new-baidu";
    expect(store.dirty).toBe(true);

    await store.saveEngine("baidu");
    expect(store.dirty).toBe(false);
  });

  it("全局项校验不过时什么都不存，引擎的改动留着", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "new-baidu";
    store.historyLimit = "-1";

    await expect(store.save()).rejects.toMatchObject({ message: "保留条数要填 0 或正整数" });
    expect(store.errorMessage).toBe("保留条数要填 0 或正整数");
    expect(api.saveOcrEngineSettings).not.toHaveBeenCalled();
    expect(api.saveOcrSettings).not.toHaveBeenCalled();
    expect(store.engineDirty("baidu")).toBe(true);
  });

  it("只敲了空格也算改动：卡片和整页一个口径，存完一起回到已保存", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "old-baidu ";

    expect(store.engineDirty("baidu")).toBe(true);
    expect(store.dirty).toBe(true);

    await store.save();
    expect(api.saveOcrEngineSettings).toHaveBeenCalledWith({
      engine: "baidu",
      values: { [BAIDU_KEY]: "old-baidu" },
    });
    expect(store.values[BAIDU_KEY]).toBe("old-baidu");
    expect(store.engineDirty("baidu")).toBe(false);
    expect(store.dirty).toBe(false);
  });

  it("后一个引擎存不下去：前面的不回退，全局项先不存；重试只补剩下的", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "new-baidu";
    store.values[PADDLE_TOKEN] = "new-paddle";
    store.activeEngine = "paddle";
    api.saveOcrEngineSettings.mockImplementation(async ({ engine }: { engine: string }) => {
      if (engine === "paddle") throw { code: "storage_error", message: "disk full" };
    });

    await expect(store.save()).rejects.toMatchObject({ code: "storage_error" });
    expect(store.errorMessage).toBe("disk full");
    expect(store.engineDirty("baidu")).toBe(false);
    expect(store.engineDirty("paddle")).toBe(true);
    expect(api.saveOcrSettings).not.toHaveBeenCalled();

    api.saveOcrEngineSettings.mockResolvedValue(undefined);
    await store.save();
    // 重试只补剩下的：存成功过的百度不再发一遍
    expect(api.saveOcrEngineSettings.mock.calls.map(([arg]) => arg.engine)).toEqual([
      "baidu",
      "paddle",
      "paddle",
    ]);
    expect(api.saveOcrEngineSettings).toHaveBeenLastCalledWith({
      engine: "paddle",
      values: { [PADDLE_TOKEN]: "new-paddle" },
    });
    expect(api.saveOcrSettings).toHaveBeenCalledTimes(1);
    expect(api.saveOcrSettings.mock.calls[0][0]).toMatchObject({ activeEngine: "paddle" });
    expect(store.dirty).toBe(false);
  });

  it("先存引擎再存全局项", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "new-baidu";
    const order: string[] = [];
    api.saveOcrEngineSettings.mockImplementation(async () => {
      order.push("engine");
    });
    api.saveOcrSettings.mockImplementation(async () => {
      order.push("settings");
    });

    await store.save();
    expect(order).toEqual(["engine", "settings"]);
  });

  it("等响应期间敲进表单的改动没存过，仍算未保存", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    api.saveOcrSettings.mockImplementation(async () => {
      store.timeoutMs = "9000";
    });

    await store.save();
    expect(api.saveOcrSettings.mock.calls[0][0]).toMatchObject({ timeoutMs: "8000" });
    expect(store.timeoutMs).toBe("9000");
    expect(store.dirty).toBe(true);
  });

  it("历史关着时不为那两个输入框报错，沿用上次保存的值", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.historyLimit = "50";
    await store.save();
    expect(api.saveOcrSettings.mock.calls[0][0]).toMatchObject({ historyLimit: 50 });

    store.historyEnabled = false;
    store.historyLimit = "";
    await store.save();
    expect(api.saveOcrSettings.mock.calls[1][0]).toMatchObject({
      historyEnabled: false,
      historyLimit: 50,
      historyDays: 30,
    });
    expect(store.historyLimit).toBe("50");
    expect(store.dirty).toBe(false);
  });

  it("加载成功过才算就绪：加载失败时表单里只是默认值", async () => {
    const store = useOcrSettingsStore();
    expect(store.loaded).toBe(false);

    api.getOcrSettings.mockRejectedValueOnce({ code: "storage_error", message: "disk" });
    await expect(store.load()).rejects.toBeDefined();
    expect(store.loaded).toBe(false);

    await store.load();
    expect(store.loaded).toBe(true);
  });

  it("等响应期间改了这个引擎的字段：输入留着，仍算未保存", async () => {
    const store = useOcrSettingsStore();
    await store.load();
    store.values[BAIDU_KEY] = "new-baidu";
    api.saveOcrEngineSettings.mockImplementation(async () => {
      store.values[BAIDU_KEY] = "typed-while-saving";
    });

    await store.save();
    expect(store.values[BAIDU_KEY]).toBe("typed-while-saving");
    expect(store.engineDirty("baidu")).toBe(true);
    expect(store.dirty).toBe(true);
  });
});
