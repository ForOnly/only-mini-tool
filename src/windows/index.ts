/** 子窗口分发：?win=<kind>&<params> → 裸根组件（不经 AppShell）。启动器、终端、编辑器、
 *  截图覆盖窗、识别结果浮层都不是从主窗口「拖出来」的，是按需建出来的独立小窗，不走 openChildWindow。 */

import { defineAsyncComponent, markRaw } from "vue";
import type { Component } from "vue";

export interface ChildWindowSpec {
  title: string;
  component: Component;
  props: Record<string, unknown>;
  /** 不挂玻璃底层与提示宿主：要透出桌面的窗口（截图覆盖窗）自己画 */
  bare?: boolean;
}

export function resolveChildWindow(query: URLSearchParams): ChildWindowSpec | null {
  const kind = query.get("win");
  if (!kind) return null;
  if (kind === "tray") {
    return {
      title: "Tray",
      component: markRaw(defineAsyncComponent(() => import("./TrayPanel.vue"))),
      props: {},
      bare: true,
    };
  }
  if (kind === "launcher") {
    return {
      title: "Launcher",
      component: markRaw(defineAsyncComponent(() => import("./LauncherWindowApp.vue"))),
      props: {},
    };
  }
  if (kind === "screenshot") {
    const rect = {
      x: Number(query.get("x")),
      y: Number(query.get("y")),
      w: Number(query.get("w")),
      h: Number(query.get("h")),
    };
    if (Object.values(rect).some((value) => !Number.isFinite(value))) {
      console.warn("[childWindow] screenshot window missing screen rect");
      return null;
    }
    return {
      title: "Screenshot",
      component: markRaw(defineAsyncComponent(() => import("./ScreenshotOverlayApp.vue"))),
      props: rect,
      bare: true,
    };
  }
  if (kind === "ocr-result") {
    return {
      title: "OCR",
      component: markRaw(defineAsyncComponent(() => import("./OcrResultPopoverApp.vue"))),
      props: {},
    };
  }
  if (kind === "terminal") {
    const sessionIds = query.getAll("sessionIds");
    const titles = query.getAll("titles");
    return {
      title: "Terminal",
      component: markRaw(defineAsyncComponent(() => import("./TerminalWindowApp.vue"))),
      props: { sessionIds, titles },
    };
  }
  if (kind === "editor") {
    const scriptId = Number(query.get("scriptId") ?? "");
    if (!Number.isFinite(scriptId) || scriptId <= 0) {
      console.warn("[childWindow] editor window missing scriptId");
      return null;
    }
    return {
      title: "Editor",
      component: markRaw(defineAsyncComponent(() => import("./EditorWindowApp.vue"))),
      props: { scriptId },
    };
  }
  console.warn("[childWindow] unknown window kind:", kind);
  return null;
}
