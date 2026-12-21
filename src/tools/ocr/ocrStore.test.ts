import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { OcrEngineInfo, OcrHistoryEntry, OcrResult } from "@/api/types";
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
  listImageFiles: vi.fn(),
  getOcrHistory: vi.fn(),
}));

const clipboard = vi.hoisted(() => ({ copyTextToClipboard: vi.fn() }));

vi.mock("@/api/ocr", () => api);
vi.mock("@/api/files", () => ({ writeTextFile: vi.fn(async () => undefined) }));
vi.mock("@/tools/ocr/copyText", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/tools/ocr/copyText")>()),
  copyTextToClipboard: clipboard.copyTextToClipboard,
}));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (path: string) => `asset://${path}` }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@/composables/messageStore", () => ({
  useMessageStore: () => ({
    warning: vi.fn(),
    success: vi.fn(),
    report: vi.fn(),
    dismissByKey: vi.fn(),
  }),
}));

const { useOcrStore } = await import("./ocrStore");
const { useOcrSettingsStore } = await import("./ocrSettingsStore");
const { ocrActivity, ocrSession } = await import("./session");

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
    api.recognizeImage.mockResolvedValue({ result: EMPTY_RESULT, historyId: 7 });
  });

  it("识别请求带上临时引擎与来源；没有临时引擎时不带", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    store.imagePath = "/tmp/a.png";

    await store.runRecognize();
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", undefined, "file");
    expect(store.historyId).toBe(7);

    store.engineOverride = "paddle";
    await store.runRecognize();
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", "paddle", "file");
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
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", "paddle", "file");

    await store.switchEngine("baidu");
    expect(store.engineOverride).toBeNull();
    expect(store.effectiveEngine).toBe("baidu");
    expect(api.recognizeImage).toHaveBeenCalledTimes(2);
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", undefined, "file");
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
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", "paddle", "file");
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

describe("ocrStore 图片队列", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    for (const mock of Object.values(api)) mock.mockClear();
    api.recognizeImage.mockImplementation(async (path: string) => ({
      result: { engine: "baidu", words: [], text: path },
      historyId: null,
    }));
  });

  it("按顺序一张一张识别，全部完成后留一条汇总，来源记为批量", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();

    await store.enqueue([
      { path: "/tmp/a.png", name: "a.png" },
      { path: "/tmp/b.png", name: "b.png" },
    ]);
    await vi.waitFor(() => expect(store.queueSummary.done).toBe(2));

    expect(api.recognizeImage.mock.calls.map((call) => call[0])).toEqual([
      "/tmp/a.png",
      "/tmp/b.png",
    ]);
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/b.png", undefined, "batch");
    expect(store.queueActive).toBe(false);
    expect(store.recent[0]?.note).toBe(
      String(i18n.global.t("ocr.queueDone", { done: 2, failed: 0 })),
    );

    // 点某一张：画布切过去，不重新识别
    api.recognizeImage.mockClear();
    store.showQueueItem(store.queue[0].id);
    expect(store.imagePath).toBe("/tmp/a.png");
    expect(store.fullText).toBe("/tmp/a.png");
    expect(api.recognizeImage).not.toHaveBeenCalled();
  });

  it("失败的留在队列里可以重试；全部取消后只剩已经完成的", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    api.recognizeImage.mockImplementation(async (path: string) => {
      if (path === "/tmp/b.png") throw { code: "ocr.network", message: "down" };
      return { result: { engine: "baidu", words: [], text: path }, historyId: null };
    });
    await store.enqueue([{ path: "/tmp/a.png" }, { path: "/tmp/b.png" }]);
    await vi.waitFor(() => expect(store.queueSummary.failed).toBe(1));
    expect(store.queue.map((item) => item.status)).toEqual(["done", "failed"]);
    expect(store.queue[1].error).toBe(i18n.global.t("errors.ocr.network"));

    // 重试：只重跑失败的那张
    api.recognizeImage.mockImplementation(async (path: string) => ({
      result: { engine: "baidu", words: [], text: path },
      historyId: null,
    }));
    api.recognizeImage.mockClear();
    store.retryQueueItem(store.queue[1].id);
    await vi.waitFor(() => expect(store.queueSummary.done).toBe(2));
    expect(api.recognizeImage).toHaveBeenCalledTimes(1);

    // 全部取消：没开始的直接拿掉，正在识别的那一张取消后也拿掉
    let cancelled = false;
    let finishRunning: () => void = () => undefined;
    api.cancelRecognize.mockImplementation(async () => {
      cancelled = true;
      finishRunning();
    });
    api.recognizeImage.mockImplementation(async (path: string) => {
      if (path === "/tmp/c.png") {
        await new Promise<void>((resolve) => {
          finishRunning = resolve;
        });
      }
      if (cancelled) throw { code: "ocr.cancelled", message: "cancelled" };
      return { result: { engine: "baidu", words: [], text: path }, historyId: null };
    });
    store.enqueue([{ path: "/tmp/c.png" }, { path: "/tmp/d.png" }]);
    await store.cancelQueue();
    await vi.waitFor(() =>
      expect(store.queue.map((item) => item.path)).toEqual(["/tmp/a.png", "/tmp/b.png"]),
    );
    api.cancelRecognize.mockImplementation(async () => undefined);
  });

  it("暂停后没开始的不跑，继续时接着跑", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    let finishFirst: () => void = () => undefined;
    api.recognizeImage.mockImplementation(async (path: string) => {
      if (path === "/tmp/a.png") {
        await new Promise<void>((resolve) => {
          finishFirst = resolve;
        });
      }
      return { result: { engine: "baidu", words: [], text: path }, historyId: null };
    });
    store.enqueue([{ path: "/tmp/a.png" }, { path: "/tmp/b.png" }]);
    store.pauseQueue();
    finishFirst();
    await vi.waitFor(() => expect(store.queue[0].status).toBe("done"));
    expect(store.queue[1].status).toBe("pending");
    expect(store.queuePaused).toBe(true);
    expect(store.queueActive).toBe(false);

    api.recognizeImage.mockClear();
    store.resumeQueue();
    await vi.waitFor(() => expect(store.queueSummary.done).toBe(2));
    expect(api.recognizeImage).toHaveBeenCalledTimes(1);
  });

  it("前台在识别时队列先不动，前台结束后接着跑", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    let finishFront: (value: { result: OcrResult; historyId: number | null }) => void = () =>
      undefined;
    api.recognizeImage.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishFront = resolve;
        }),
    );
    store.imagePath = "/tmp/front.png";
    void store.runRecognize();
    store.enqueue([{ path: "/tmp/a.png" }]);
    await Promise.resolve();
    expect(api.recognizeImage).toHaveBeenCalledTimes(1);

    finishFront({ result: EMPTY_RESULT, historyId: 1 });
    await vi.waitFor(() => expect(store.queueSummary.done).toBe(1));
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/a.png", undefined, "batch");
  });
});

describe("ocrStore 后台识别与最近完成", () => {
  const HISTORY_ENTRY: OcrHistoryEntry = {
    id: 7,
    createdAt: "2026-12-18 02:00:00",
    source: "screenshot",
    engine: "paddle",
    imagePath: "/hist/7.png",
    width: 10,
    height: 10,
    text: "历史里的全文",
    words: [],
  };
  const SHOT_TEXT = { engine: "baidu", words: [], text: "你好 world" };

  beforeEach(() => {
    setActivePinia(createPinia());
    for (const mock of Object.values(api)) mock.mockClear();
    clipboard.copyTextToClipboard.mockReset().mockResolvedValue(undefined);
    api.recognizeImage.mockResolvedValue({ result: SHOT_TEXT, historyId: 7 });
    api.getOcrHistory.mockResolvedValue(HISTORY_ENTRY);
  });

  it("后台识别不占画布，按来源入库并记进最近完成；自动复制开着就复制全文", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();

    api.recognizeImage.mockResolvedValue({
      result: { ...SHOT_TEXT, engine: "paddle" },
      historyId: 7,
    });
    const outcome = await store.recognizeInBackground("/tmp/shot.png", "screenshot", "截图", {
      engine: "paddle",
      autoCopy: true,
    });

    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/shot.png", "paddle", "screenshot");
    expect(clipboard.copyTextToClipboard).toHaveBeenCalledWith("你好 world");
    expect(outcome.historyId).toBe(7);
    expect(store.imagePath).toBeNull();
    expect(store.backgroundBusy).toBe(false);
    expect(store.recent[0]).toMatchObject({
      title: "截图",
      status: "completed",
      historyId: 7,
      engine: "paddle",
      path: "/tmp/shot.png",
      source: "screenshot",
    });
    expect(store.recent[0]?.note).toBe(
      String(i18n.global.t("ocr.notifyCharsCopied", { count: 7 })),
    );
  });

  it("前台或队列在识别时后台识别进不来", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    let finishFront: (value: { result: OcrResult; historyId: number | null }) => void = () =>
      undefined;
    api.recognizeImage.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishFront = resolve;
        }),
    );

    store.imagePath = "/tmp/front.png";
    void store.runRecognize();
    await expect(store.recognizeInBackground("/tmp/b.png", "file", "b.png")).rejects.toMatchObject({
      code: "ocr.busy",
    });

    finishFront({ result: EMPTY_RESULT, historyId: 1 });
    await vi.waitFor(() => expect(store.busy).toBe(false));
    expect(store.recent).toHaveLength(1);
  });

  it("失败记一条带原因的最近完成，取消的不记；点开时把图和原因摆回画布，不重新识别", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();

    api.recognizeImage.mockRejectedValueOnce({ code: "ocr.not_configured", message: "" });
    await expect(
      store.recognizeInBackground("/tmp/miss.png", "screenshot", "截图"),
    ).rejects.toMatchObject({ code: "ocr.not_configured" });
    expect(store.recent[0]).toMatchObject({
      status: "failed",
      historyId: null,
      path: "/tmp/miss.png",
    });
    expect(store.recent[0]?.note).toBe(i18n.global.t("errors.ocr.not_configured"));

    api.recognizeImage.mockRejectedValueOnce({ code: "ocr.cancelled", message: "" });
    await expect(
      store.recognizeInBackground("/tmp/gone.png", "file", "gone.png"),
    ).rejects.toMatchObject({
      code: "ocr.cancelled",
    });
    expect(store.recent).toHaveLength(1);

    await store.openRecent(store.recent[0]);
    expect(store.imagePath).toBe("/tmp/miss.png");
    expect(store.result).toBeNull();
    expect(store.lastError).toBe(i18n.global.t("errors.ocr.not_configured"));
    expect(api.recognizeImage).toHaveBeenCalledTimes(2);
  });

  it("入了库的从历史记录取回：带着当时的引擎；工具没进过页面时配置先取再比", async () => {
    // 后台识别不指定引擎，用哪个由后端按已保存的默认引擎定，结果里带回来
    api.getOcrSettings.mockResolvedValue({
      engines: [BAIDU, PADDLE],
      values: {},
      activeEngine: "baidu",
      timeoutMs: "60000",
      inspectorPlacement: "right",
      historyEnabled: true,
      historyLimit: 200,
      historyDays: 30,
      screenshotCopy: true,
    });
    api.recognizeImage.mockResolvedValue({
      result: { ...SHOT_TEXT, engine: "paddle" },
      historyId: 7,
    });
    const store = useOcrStore();
    await store.recognizeInBackground("/tmp/shot.png", "screenshot", "截图");
    expect(api.recognizeImage).toHaveBeenLastCalledWith("/tmp/shot.png", undefined, "screenshot");
    expect(store.recent[0]?.engine).toBe("paddle");

    await store.openRecent(store.recent[0]);

    expect(api.getOcrSettings).toHaveBeenCalledTimes(1);
    expect(api.getOcrHistory).toHaveBeenCalledWith(7);
    expect(store.historyId).toBe(7);
    expect(store.fullText).toBe("历史里的全文");
    expect(store.engineOverride).toBe("paddle");
    expect(api.recognizeImage).toHaveBeenCalledTimes(1);

    // 用的就是默认引擎：不留临时值
    api.recognizeImage.mockResolvedValue({
      result: { ...SHOT_TEXT, engine: "baidu" },
      historyId: 8,
    });
    await store.recognizeInBackground("/tmp/shot2.png", "screenshot", "截图");
    await store.openRecent(store.recent[0]);
    expect(api.getOcrSettings).toHaveBeenCalledTimes(1);
    expect(store.engineOverride).toBeNull();
  });

  it("活动面板读到的进行中、最近完成与退出提示", async () => {
    seedSettings(FULL_VALUES);
    const store = useOcrStore();
    let finish: (value: { result: OcrResult; historyId: number | null }) => void = () => undefined;
    api.recognizeImage.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    );

    const pending = store.recognizeInBackground("/tmp/shot.png", "screenshot", "截图");
    expect(ocrActivity.running()).toEqual([
      expect.objectContaining({ id: "background", title: "截图", status: "running" }),
    ]);
    finish({ result: { engine: "baidu", words: [], text: "字" }, historyId: null });
    await pending;
    expect(ocrActivity.running()).toEqual([]);

    const finished = ocrActivity.recent()[0];
    expect(finished).toMatchObject({ id: store.recent[0].id, title: "截图", status: "completed" });
    expect(ocrActivity.notify?.text(finished).body).toBe(
      String(i18n.global.t("ocr.notifyChars", { count: 1 })),
    );

    // 队列在识别：点名第几张、哪一张；被取消的那张退回等待，退出时要提示
    let rejectQueue: (reason: unknown) => void = () => undefined;
    api.recognizeImage.mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          rejectQueue = reject;
        }),
    );
    store.enqueue([
      { path: "/tmp/a.png", name: "a.png" },
      { path: "/tmp/b.png", name: "b.png" },
    ]);
    expect(ocrActivity.running()).toEqual([
      expect.objectContaining({
        title: String(
          i18n.global.t("ocr.queueRunningTitle", { index: 1, total: 2, name: "a.png" }),
        ),
      }),
    ]);
    expect(ocrSession.exitWarnings()).toEqual([
      String(i18n.global.t("shell.exitConfirmOcrQueue", { count: 2 })),
    ]);

    // 暂住队列再取消：被取消的那张退回等待，后面的不再开跑
    store.pauseQueue();
    rejectQueue({ code: "ocr.cancelled", message: "" });
    await vi.waitFor(() =>
      expect(store.queue.map((item) => item.status)).toEqual(["pending", "pending"]),
    );
    expect(ocrActivity.running()).toEqual([]);
  });
});
