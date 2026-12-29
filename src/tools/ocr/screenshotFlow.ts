/** 截图识别的全程：定格屏幕 → 每块屏幕盖一层覆盖窗 → 选定区域后从定格里裁图 → 识别 → 结果浮层。
 *  覆盖窗与浮层只管画；裁图、识别、复制、打开主窗口都在主窗口这边做。 */

import { emit, type UnlistenFn } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  availableMonitors,
  cursorPosition,
  monitorFromPoint,
  PhysicalPosition,
  primaryMonitor,
  type Monitor,
} from "@tauri-apps/api/window";

import { beginScreenshot, captureScreenRegion, endScreenshot, getOcrSettings } from "@/api/ocr";
import type {
  OcrOutcome,
  OcrPopoverAction,
  OcrPopoverContent,
  OcrSettingsBundle,
  ScreenRegion,
} from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { i18n } from "@/i18n";
import { revealMainWindow } from "@/platform/mainWindow";
import { onInterWindowEvent } from "@/platform/events";
import { useNotificationStore } from "@/platform/notificationStore";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { router } from "@/router";
import { copyTextToClipboard } from "@/tools/ocr/copyText";
import { useOcrStore } from "@/tools/ocr/ocrStore";
import { formatAppError, getErrorCode } from "@/utils/error";

const { t } = i18n.global;

const OVERLAY_PREFIX = "screenshot-";
const POPOVER_LABEL = "ocr-result";
/** 覆盖窗加载的等待上限：到点还没就绪就当开不出来，收场报错 */
const READY_TIMEOUT_MS = 4000;
/** 浮层尺寸与离选区的间距（逻辑像素） */
const POPOVER_WIDTH = 460;
const POPOVER_HEIGHT = 280;
const POPOVER_GAP = 8;

let active: Promise<void> | null = null;

/** 进入截图识别。同一时刻只跑一次：快捷键连按、托盘连点都并进同一次。
 *  `intoPage`：在 OCR 页里发起的，结果直接进页面，不弹浮层。 */
export function startScreenshot(options: { intoPage?: boolean } = {}): Promise<void> {
  active ??= run(options).finally(() => {
    active = null;
  });
  return active;
}

async function run(options: { intoPage?: boolean }): Promise<void> {
  const ocr = useOcrStore();
  // 页面或队列在识别时不冻结屏幕：选完了也只能得到一句「请稍后」
  if (ocr.queueActive || ocr.busy) {
    ocr.blocked();
    return;
  }
  // 上一张截图还在后台识别就顶掉它：新的框选是更新的意图
  await ocr.cancelBackground();
  // 页面里发起的用应用内提示；后台发起时人在别的窗口，错误走通知
  const fail = (err: unknown) => {
    if (options.intoPage) {
      useMessageStore().report(err);
    } else {
      void useNotificationStore().push("ocr", t("ocr.screenshotTitle"), formatAppError(err, t));
    }
  };
  let frozen = false;
  try {
    if (!options.intoPage) {
      const saved = await getOcrSettings();
      // 一个能用的引擎都没有就别冻结屏幕：框选完也只能得到一句「去配置」。浮层贴着鼠标出现
      if (!saved.engines.some((engine) => engineConfigured(saved, engine.id))) {
        const cursor = await cursorPosition();
        await presentPopover(null, { x: cursor.x, y: cursor.y, width: 0, height: 0 });
        return;
      }
    }
    await beginScreenshot();
    frozen = true;
    const region = await selectRegion();
    if (!region) return;
    const path = await captureScreenRegion(region);
    await endScreenshot();
    frozen = false;
    if (options.intoPage) {
      await ocr.loadScreenshot(path);
    } else {
      await presentPopover(path, region);
    }
  } catch (err) {
    fail(err);
  } finally {
    if (frozen) await endScreenshot().catch(() => undefined);
  }
}

/** 建覆盖窗，等各块屏幕都画好再一起显示；返回选定的物理像素区域，取消返回 null。 */
async function selectRegion(): Promise<ScreenRegion | null> {
  const monitors = await availableMonitors();
  if (monitors.length === 0) {
    throw { code: "app.screen_capture_failed" };
  }
  const labels = monitors.map((_, index) => `${OVERLAY_PREFIX}${index}`);

  let settle: (region: ScreenRegion | null) => void = () => undefined;
  const selected = new Promise<ScreenRegion | null>((resolve) => {
    settle = resolve;
  });
  let readyCount = 0;
  let allReady: () => void = () => undefined;
  const ready = new Promise<void>((resolve) => {
    allReady = resolve;
  });
  const stops: UnlistenFn[] = [];
  try {
    // 监听先于建窗挂好：覆盖窗一挂载就会报就绪，晚了就错过
    stops.push(await onInterWindowEvent("screenshot-select", ({ payload }) => settle(payload)));
    stops.push(await onInterWindowEvent("screenshot-cancel", () => settle(null)));
    stops.push(
      await onInterWindowEvent("screenshot-ready", () => {
        readyCount += 1;
        if (readyCount >= monitors.length) allReady();
      }),
    );
    // 上一次没关干净的先收掉，否则同名窗口建不出来
    await closeOverlays(labels);
    const overlays = await Promise.all(monitors.map(createOverlay));

    let timer: ReturnType<typeof setTimeout> | undefined;
    const timedOut = new Promise<never>((_, reject) => {
      timer = setTimeout(() => reject({ code: "childWindowCreate" }), READY_TIMEOUT_MS);
    });
    try {
      await Promise.race([ready, timedOut]);
    } finally {
      clearTimeout(timer);
    }
    await Promise.all(overlays.map((overlay) => overlay.show()));
    // 鼠标所在的那块屏拿焦点，Esc 才有地方去
    const cursor = await cursorPosition();
    const index = monitors.findIndex(
      (monitor) =>
        cursor.x >= monitor.position.x &&
        cursor.x < monitor.position.x + monitor.size.width &&
        cursor.y >= monitor.position.y &&
        cursor.y < monitor.position.y + monitor.size.height,
    );
    await overlays[index >= 0 ? index : 0]?.setFocus();
    return await selected;
  } finally {
    for (const stop of stops) stop();
    // 发出选区的那层会自己关；其余几层（包括出错时）在这里收
    await closeOverlays(labels);
  }
}

/** 建一层覆盖窗。位置与尺寸按逻辑像素给，除以这块屏幕的缩放比例——窗口落到哪块屏，
 *  系统就按那块屏的比例换成物理像素。建窗的 IPC 不等窗口真的建好，所以这里不能接着挪它。 */
function createOverlay(monitor: Monitor, index: number): WebviewWindow {
  const { x, y } = monitor.position;
  const { width, height } = monitor.size;
  const query = new URLSearchParams({
    win: "screenshot",
    x: String(x),
    y: String(y),
    w: String(width),
    h: String(height),
  });
  const overlay = new WebviewWindow(`${OVERLAY_PREFIX}${index}`, {
    url: new URL(`?${query}`, window.location.href).href,
    title: t("ocr.screenshotTitle"),
    x: x / monitor.scaleFactor,
    y: y / monitor.scaleFactor,
    width: width / monitor.scaleFactor,
    height: height / monitor.scaleFactor,
    decorations: false,
    resizable: false,
    alwaysOnTop: true,
    skipTaskbar: true,
    transparent: true,
    shadow: false,
    visible: false,
    focus: false,
  });
  overlay.once("tauri://error", (event) => {
    console.error("[screenshot] overlay create failed:", event.payload);
  });
  return overlay;
}

async function closeOverlays(labels: string[]): Promise<void> {
  for (const label of labels) {
    const overlay = await WebviewWindow.getByLabel(label);
    if (!overlay) continue;
    // 自己先关掉的那层这里会扑空，属于正常收尾
    await overlay.close().catch(() => undefined);
  }
}

/** 引擎能不能直接拿来识别：必填字段都填了才算，和配置页、后端识别前是同一条规则 */
function engineConfigured(saved: OcrSettingsBundle, id: string): boolean {
  return (
    saved.engines
      .find((engine) => engine.id === id)
      ?.fields.filter((field) => field.required)
      .every((field) => (saved.values[field.settingKey] ?? "").trim() !== "") ?? true
  );
}

/** 结果浮层贴着选区出现：先显示识别进度，结果到了换成全文（浮层上可切成分条）。浮层不因失焦收起，
 *  由人在浮层上关掉；关掉之后才出的结果由活动面板发通知兜底。`path` 为空表示还没截图就发现没有能用的引擎：
 *  浮层只留「去配置」。 */
async function presentPopover(path: string | null, region: ScreenRegion): Promise<void> {
  const ocr = useOcrStore();
  // 另取一份已保存的配置：配置页里可能还压着没保存的草稿，不能去动它，也不该拿草稿当生效值
  const saved = await getOcrSettings();
  const otherEngines = (current: string) =>
    saved.engines
      .map((engine) => engine.id)
      .filter((id) => id !== current && engineConfigured(saved, id));

  let content: OcrPopoverContent = path
    ? {
        engine: saved.activeEngine,
        loading: true,
        text: "",
        items: [],
        notConfigured: false,
        otherEngines: [],
      }
    : {
        engine: saved.activeEngine,
        loading: false,
        text: "",
        items: [],
        error: t("errors.ocr.not_configured"),
        notConfigured: true,
        otherEngines: [],
      };
  let outcome: OcrOutcome | null = null;
  let popover: WebviewWindow | null = null;
  const stops: UnlistenFn[] = [];
  const report = (err: unknown) => useMessageStore().report(err);

  const recognize = async (engine: string) => {
    // 没有图可识别：这个浮层只负责把人带去配置
    if (!path) return;
    content = { ...content, engine, loading: true, text: "", items: [], error: undefined };
    await emit("ocr-popover-show", content);
    try {
      outcome = await ocr.recognizeInBackground(path, "screenshot", t("ocr.screenshotName"), {
        engine,
        autoCopy: saved.screenshotCopy,
      });
      content = {
        engine,
        loading: false,
        text: outcome.result.text,
        items: outcome.result.words.map((word) => word.text).filter((text) => text.trim() !== ""),
        notConfigured: false,
        otherEngines: otherEngines(engine),
      };
    } catch (err) {
      outcome = null;
      content = {
        engine,
        loading: false,
        text: "",
        items: [],
        error: formatAppError(err, t),
        notConfigured: getErrorCode(err) === "ocr.not_configured",
        otherEngines: otherEngines(engine),
      };
    }
    await emit("ocr-popover-show", content);
  };

  const closePopover = async () => {
    for (const stop of stops.splice(0)) stop();
    await popover?.close().catch(() => undefined);
    popover = null;
  };

  /** 「打开主窗口」：这条结果进画布与结果面板；「去配置」落到当前引擎的配置卡片 */
  const openInMain = async (kind: "open" | "configure") => {
    await closePopover();
    await revealMainWindow();
    if (kind === "configure") {
      await router.push({ path: "/tool-config/ocr", query: { engine: content.engine } });
      return;
    }
    await useToolSessionStore().open("ocr");
    const item = path ? ocr.latestRecentFor(path) : undefined;
    if (item) await ocr.openRecent(item);
    await router.push({ name: "page:ocr" });
  };

  const onAction = async (action: OcrPopoverAction) => {
    switch (action.kind) {
      case "copy":
        if (outcome?.result.text) await copyTextToClipboard(outcome.result.text);
        return;
      case "copyItem": {
        const item = content.items[action.index];
        if (item !== undefined) await copyTextToClipboard(item);
        return;
      }
      case "retry":
        await recognize(content.engine);
        return;
      case "useEngine":
        await recognize(action.engine);
        return;
      case "open":
      case "configure":
        await openInMain(action.kind);
        return;
      case "close":
        await closePopover();
    }
  };

  const anchor = await popoverAnchor(region);
  try {
    // 监听先于建窗挂好：浮层一挂载就会来要内容，晚了就错过
    stops.push(
      await onInterWindowEvent("ocr-popover-ready", async () => {
        await emit("ocr-popover-show", content);
        // 浮层挂载了窗口才一定在：这时再按物理像素钉准落点，建窗刚发出时挪它会扑空
        await popover?.setPosition(new PhysicalPosition(anchor.x, anchor.y));
        await popover?.show();
        await popover?.setFocus();
      }),
    );
    stops.push(
      await onInterWindowEvent("ocr-popover-action", ({ payload }) => {
        void onAction(payload).catch(report);
      }),
    );
    popover = await createPopover(anchor);
    stops.push(
      await popover.once("tauri://destroyed", () => {
        for (const stop of stops.splice(0)) stop();
      }),
    );
  } catch (err) {
    await closePopover();
    throw err;
  }
  // 浮层自己管后面的事（重识别、换引擎、关闭），截图流程到这儿就结束
  if (path) void recognize(content.engine).catch(report);
}

/** 浮层的落点（物理像素）与缩放比例：贴着选区下沿，下面放不下换到上面，左右出屏收回来 */
async function popoverAnchor(region: ScreenRegion) {
  const monitor = (await monitorFromPoint(region.x, region.y)) ?? (await primaryMonitor());
  const scale = monitor?.scaleFactor ?? 1;
  const width = Math.round(POPOVER_WIDTH * scale);
  const height = Math.round(POPOVER_HEIGHT * scale);
  const gap = Math.round(POPOVER_GAP * scale);
  let x = region.x;
  let y = region.y + region.height + gap;
  if (monitor) {
    const right = monitor.position.x + monitor.size.width;
    const bottom = monitor.position.y + monitor.size.height;
    x = Math.min(Math.max(x, monitor.position.x), right - width);
    if (y + height > bottom) {
      y = Math.max(monitor.position.y, region.y - height - gap);
    }
  }
  return { x, y, scale };
}

async function createPopover(anchor: {
  x: number;
  y: number;
  scale: number;
}): Promise<WebviewWindow> {
  await (await WebviewWindow.getByLabel(POPOVER_LABEL))?.destroy().catch(() => undefined);
  const popover = new WebviewWindow(POPOVER_LABEL, {
    url: new URL("?win=ocr-result", window.location.href).href,
    title: t("ocr.screenshotTitle"),
    width: POPOVER_WIDTH,
    height: POPOVER_HEIGHT,
    x: anchor.x / anchor.scale,
    y: anchor.y / anchor.scale,
    decorations: false,
    resizable: false,
    alwaysOnTop: true,
    skipTaskbar: true,
    shadow: true,
    visible: false,
    focus: false,
  });
  popover.once("tauri://error", (event) => {
    console.error("[screenshot] popover create failed:", event.payload);
  });
  return popover;
}
