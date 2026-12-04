import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { OcrEngineInfo, OcrResult } from "@/api/types";
import { i18n } from "@/i18n";

const api = vi.hoisted(() => ({
  recognizeImage: vi.fn(),
  cancelRecognize: vi.fn(async () => undefined),
  clearOcrTemp: vi.fn(async () => undefined),
  rotateImageOrientation: vi.fn(),
  saveClipboardImage: vi.fn(),
  stageImageBytes: vi.fn(),
  stageImageFile: vi.fn(),
  getOcrSettings: vi.fn(),
  saveOcrSettings: vi.fn(),
}));

vi.mock("@/api/ocr", () => api);
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (path: string) => `asset://${path}` }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@/composables/messageStore", () => ({
  useMessageStore: () => ({ warning: vi.fn(), dismissByKey: vi.fn() }),
}));

const { useOcrStore } = await import("./ocrStore");
const { useOcrSettingsStore } = await import("./ocrSettingsStore");

const BAIDU: OcrEngineInfo = {
  id: "baidu",
  fields: [
    { name: "api_key", settingKey: "ocr.engine.baidu.api_key", required: true, kind: "password" },
    {
      name: "secret_key",
      settingKey: "ocr.engine.baidu.secret_key",
      required: true,
      kind: "password",
    },
  ],
};
const PADDLE: OcrEngineInfo = {
  id: "paddle",
  fields: [
    {
      name: "access_token",
      settingKey: "ocr.engine.paddle.access_token",
      required: true,
      kind: "password",
    },
    { name: "model", settingKey: "ocr.engine.paddle.model", required: false, kind: "text" },
  ],
};
const FULL_VALUES = {
  "ocr.engine.baidu.api_key": "ak",
  "ocr.engine.baidu.secret_key": "sk",
  "ocr.engine.paddle.access_token": "token",
};
const EMPTY_RESULT: OcrResult = { engine: "x", words: [], text: "" };

function seedSettings(values: Record<string, string>) {
  const settings = useOcrSettingsStore();
  settings.engines = [BAIDU, PADDLE];
  settings.values = values;
  settings.activeEngine = "baidu";
  return settings;
}

describe("ocrStore 引擎切换", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    for (const mock of Object.values(api)) mock.mockClear();
    api.recognizeImage.mockResolvedValue(EMPTY_RESULT);
  });

  it("识别请求带上临时引擎；没有临时引擎时不带", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    store.imagePath = "/tmp/a.png";

    await store.runRecognize();
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", undefined);

    store.engineOverride = "paddle";
    await store.runRecognize();
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", "paddle");
  });

  it("切到别的引擎立即重识别；选回默认引擎清掉临时值", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    store.imagePath = "/tmp/a.png";
    expect(store.effectiveEngine).toBe("baidu");

    await store.switchEngine("paddle");
    expect(store.engineOverride).toBe("paddle");
    expect(store.effectiveEngine).toBe("paddle");
    expect(api.recognizeImage).toHaveBeenCalledTimes(1);
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", "paddle");

    await store.switchEngine("baidu");
    expect(store.engineOverride).toBeNull();
    expect(store.effectiveEngine).toBe("baidu");
    expect(api.recognizeImage).toHaveBeenCalledTimes(2);
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", undefined);
  });

  it("选的还是当前引擎：不记录也不识别", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    store.imagePath = "/tmp/a.png";

    await store.switchEngine("baidu");
    expect(store.engineOverride).toBeNull();
    expect(api.recognizeImage).not.toHaveBeenCalled();
  });

  it("没有图片时切换只记录，不识别", async () => {
    seedSettings({ "ocr.engine.baidu.api_key": "ak", "ocr.engine.baidu.secret_key": "sk" });
    const store = useOcrStore();

    await store.switchEngine("paddle");
    expect(store.engineOverride).toBe("paddle");
    expect(store.lastError).toBeNull();
    expect(api.recognizeImage).not.toHaveBeenCalled();
  });

  it("有图片但引擎没配密钥：不发请求，按识别失败处理，配好后重试即用该引擎", async () => {
    const settings = seedSettings({
      "ocr.engine.baidu.api_key": "ak",
      "ocr.engine.baidu.secret_key": "sk",
    });
    const store = useOcrStore();
    store.imagePath = "/tmp/a.png";
    await store.runRecognize();
    expect(store.result).toEqual(EMPTY_RESULT);

    api.recognizeImage.mockClear();
    await store.switchEngine("paddle");
    expect(api.recognizeImage).not.toHaveBeenCalled();
    expect(store.result).toBeNull();
    expect(store.lastError).toBe(i18n.global.t("errors.ocr.not_configured"));

    // 配好密钥后点「重试」
    settings.values["ocr.engine.paddle.access_token"] = "token";
    await store.runRecognize();
    expect(api.recognizeImage).toHaveBeenCalledTimes(1);
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", "paddle");
    expect(store.lastError).toBeNull();
  });

  it("engineConfigured：必填缺失、齐全、未知引擎", () => {
    const settings = seedSettings({
      "ocr.engine.baidu.api_key": "ak",
      "ocr.engine.baidu.secret_key": "  ",
      "ocr.engine.paddle.access_token": "token",
    });
    expect(settings.engineConfigured("baidu")).toBe(false);
    expect(settings.engineConfigured("paddle")).toBe(true);
    expect(settings.engineConfigured("unknown")).toBe(true);
  });
});
