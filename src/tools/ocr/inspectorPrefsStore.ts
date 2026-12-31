import { ref } from "vue";
import { defineStore } from "pinia";

import { usePersistedRef } from "@/composables/usePersistedRef";

/** localStorage：结果面板尺寸（像素）。 */
export const LS_INSPECTOR_WIDTH = "ocr.inspector.size.width";
export const LS_INSPECTOR_HEIGHT = "ocr.inspector.size.height";

export const INSPECTOR_WIDTH_MIN = 240;
export const INSPECTOR_WIDTH_MAX = 560;
export const INSPECTOR_WIDTH_DEFAULT = 320;

export const INSPECTOR_HEIGHT_MIN = 160;
/** 相对工作区高度的上限比例。 */
export const INSPECTOR_HEIGHT_MAX_RATIO = 0.7;
export const INSPECTOR_HEIGHT_DEFAULT_RATIO = 0.4;

export type InspectorTab = "words" | "full" | "log";

function readStoredPx(key: string): number | null {
  try {
    const raw = localStorage.getItem(key);
    if (raw == null || raw === "") {
      return null;
    }
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
  } catch {
    return null;
  }
}

function writeStoredPx(key: string, px: number) {
  try {
    localStorage.setItem(key, String(Math.round(px)));
  } catch {
    /* ignore quota / private mode */
  }
}

function clamp(n: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, n));
}

/** 结果面板的界面偏好：尺寸、折叠态、当前标签，都记在 localStorage。 */
export const useInspectorPrefsStore = defineStore("inspectorPrefs", () => {
  const storedW = readStoredPx(LS_INSPECTOR_WIDTH);
  const widthPx = ref(
    clamp(storedW ?? INSPECTOR_WIDTH_DEFAULT, INSPECTOR_WIDTH_MIN, INSPECTOR_WIDTH_MAX),
  );

  const storedH = readStoredPx(LS_INSPECTOR_HEIGHT);
  const heightPx = ref(storedH != null && storedH >= INSPECTOR_HEIGHT_MIN ? storedH : null);

  const collapsed = usePersistedRef<boolean>("ocr.inspector.collapsed", false);
  const tab = usePersistedRef<InspectorTab>("ocr.inspector.tab", "words");
  if (!["words", "full", "log"].includes(tab.value)) {
    tab.value = "words";
  }
  /** 识别历史面板开着；关掉工具就收起，不记 */
  const historyOpen = ref(false);

  function setWidth(px: number, persist = true) {
    const next = clamp(Math.round(px), INSPECTOR_WIDTH_MIN, INSPECTOR_WIDTH_MAX);
    widthPx.value = next;
    if (persist) writeStoredPx(LS_INSPECTOR_WIDTH, next);
  }

  /** workspaceH：工作区高度，用于钳制最大高度。 */
  function setHeight(px: number, workspaceH?: number, persist = true) {
    const max =
      workspaceH != null && workspaceH > 0
        ? Math.max(INSPECTOR_HEIGHT_MIN, Math.floor(workspaceH * INSPECTOR_HEIGHT_MAX_RATIO))
        : Number.POSITIVE_INFINITY;
    const next = clamp(Math.round(px), INSPECTOR_HEIGHT_MIN, max);
    heightPx.value = next;
    if (persist) writeStoredPx(LS_INSPECTOR_HEIGHT, next);
  }

  /** 无存储时按工作区高度给默认高度。 */
  function ensureHeight(workspaceH: number) {
    if (heightPx.value != null) {
      setHeight(heightPx.value, workspaceH);
      return;
    }
    if (workspaceH <= 0) {
      return;
    }
    setHeight(workspaceH * INSPECTOR_HEIGHT_DEFAULT_RATIO, workspaceH);
  }

  /** 宽高回到默认；`workspaceH` 是当前工作区高度，默认高度按它的比例算。 */
  function resetSize(workspaceH: number) {
    widthPx.value = INSPECTOR_WIDTH_DEFAULT;
    writeStoredPx(LS_INSPECTOR_WIDTH, INSPECTOR_WIDTH_DEFAULT);
    if (workspaceH > 0) {
      setHeight(workspaceH * INSPECTOR_HEIGHT_DEFAULT_RATIO, workspaceH);
    }
  }

  return {
    widthPx,
    heightPx,
    collapsed,
    historyOpen,
    tab,
    setWidth,
    setHeight,
    ensureHeight,
    resetSize,
  };
});
