import { convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { computed, ref } from "vue";
import { defineStore } from "pinia";

import {
  cancelRecognize,
  clearOcrTemp,
  recognizeImage,
  rotateImageOrientation,
  saveClipboardImage,
  stageImageBytes,
  stageImageFile,
} from "@/api/ocr";
import type { OcrResult } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { i18n } from "@/i18n";
import { copyTextToClipboard, extFromImageBlob } from "@/tools/ocr/copyText";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { formatAppError, getErrorCode } from "@/utils/error";

export type CopyLogEntry = {
  id: string;
  text: string;
  at: number;
};

const ZOOM_MIN = 0.1;
const ZOOM_MAX = 5;
/** 粘贴/字节入库上限（与后端 stage_image_bytes 一致）。 */
const MAX_STAGE_BYTES = 8 * 1024 * 1024;
const COPY_LOG_MAX = 50;

function tr(key: string): string {
  return String(i18n.global.t(key));
}

function errMsg(error: unknown): string {
  return formatAppError(error, tr);
}

function revokeDisplayUrl(url: string | null) {
  if (url && url.startsWith("blob:")) {
    URL.revokeObjectURL(url);
  }
}

export const useOcrStore = defineStore("ocr", () => {
  const imagePath = ref<string | null>(null);
  const imageUrl = ref<string | null>(null);
  const result = ref<OcrResult | null>(null);
  const busy = ref(false);
  const boxesVisible = ref(true);
  const highlightIndex = ref<number | null>(null);
  const zoom = ref(1);
  const panX = ref(0);
  const panY = ref(0);
  const lastError = ref<string | null>(null);
  /** 上次识别被取消：结果为空但不是「识别完成无文字」，展示要区分 */
  const cancelled = ref(false);
  const imageNaturalWidth = ref(0);
  const imageNaturalHeight = ref(0);
  /** 画布双击等主动定位列表项（与 hover 高亮分离）。 */
  const revealIndex = ref<number | null>(null);
  const revealSeq = ref(0);
  /** 本会话复制历史（换图 / 清除时清空）。 */
  const copyLog = ref<CopyLogEntry[]>([]);

  /** 识别页临时切换的引擎，只对本次打开生效；null = 用配置里的默认引擎。
   *  随工具关闭一起销毁，不写设置。 */
  const engineOverride = ref<string | null>(null);
  const settings = useOcrSettingsStore();
  const effectiveEngine = computed(() => engineOverride.value ?? settings.activeEngine);

  /** 关闭/清除/取消时递增，丢弃进行中的识别写回。 */
  let sessionGen = 0;

  const hasImage = computed(() => !!imagePath.value);
  const words = computed(() => result.value?.words ?? []);
  const fullText = computed(() => result.value?.text ?? "");

  function stale(gen: number): boolean {
    return gen !== sessionGen;
  }

  function warnBusyBlocked() {
    useMessageStore().warning(tr("ocr.busyBlocked"));
  }

  function setDisplayUrl(next: string) {
    revokeDisplayUrl(imageUrl.value);
    imageUrl.value = next;
  }

  function clearCopyLog() {
    copyLog.value = [];
  }

  function appendCopyLog(text: string) {
    const entry: CopyLogEntry = {
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
      text,
      at: Date.now(),
    };
    copyLog.value = [entry, ...copyLog.value].slice(0, COPY_LOG_MAX);
  }

  function setHighlight(index: number | null) {
    highlightIndex.value = index;
  }

  /** 高亮并请求结果列表滚动到该项。 */
  function revealWord(index: number) {
    highlightIndex.value = index;
    revealIndex.value = index;
    revealSeq.value += 1;
  }

  function setZoom(next: number) {
    zoom.value = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, next));
  }

  /** 以视口坐标为锚点缩放 */
  function zoomAt(nextZoom: number, anchorX: number, anchorY: number) {
    const clamped = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, nextZoom));
    const prev = zoom.value;
    if (prev === 0) {
      zoom.value = clamped;
      return;
    }
    const scale = clamped / prev;
    panX.value = anchorX - (anchorX - panX.value) * scale;
    panY.value = anchorY - (anchorY - panY.value) * scale;
    zoom.value = clamped;
  }

  function panBy(dx: number, dy: number) {
    panX.value += dx;
    panY.value += dy;
  }

  /** 按视口尺寸适配图片并居中；一律经 setZoom 钳制。 */
  function fitToView(
    viewportW: number,
    viewportH: number,
    naturalW = imageNaturalWidth.value,
    naturalH = imageNaturalHeight.value,
  ) {
    if (naturalW <= 0 || naturalH <= 0 || viewportW <= 0 || viewportH <= 0) {
      return;
    }
    const pad = 16;
    const vw = Math.max(1, viewportW - pad * 2);
    const vh = Math.max(1, viewportH - pad * 2);
    const nextZoom = Math.min(1, vw / naturalW, vh / naturalH);
    setZoom(nextZoom);
    panX.value = (viewportW - naturalW * zoom.value) / 2;
    panY.value = (viewportH - naturalH * zoom.value) / 2;
  }

  function zoomIn() {
    setZoom(zoom.value * 1.25);
  }

  function zoomOut() {
    setZoom(zoom.value / 1.25);
  }

  function resetView() {
    zoom.value = 1;
    panX.value = 0;
    panY.value = 0;
  }

  function setImageSize(width: number, height: number) {
    imageNaturalWidth.value = width;
    imageNaturalHeight.value = height;
  }

  async function loadPath(
    path: string,
    options: { autoRecognize?: boolean; displayUrl?: string } = {},
  ) {
    const { autoRecognize = true, displayUrl } = options;
    imagePath.value = path;
    setDisplayUrl(displayUrl ?? convertFileSrc(path));
    result.value = null;
    highlightIndex.value = null;
    lastError.value = null;
    cancelled.value = false;
    clearCopyLog();
    resetView();
    if (autoRecognize) {
      await runRecognize();
    }
  }

  async function runRecognize() {
    if (!imagePath.value || busy.value) {
      return;
    }
    const gen = sessionGen;
    busy.value = true;
    lastError.value = null;
    cancelled.value = false;
    try {
      const ocr = await recognizeImage(imagePath.value, engineOverride.value ?? undefined);
      if (stale(gen)) {
        return;
      }
      result.value = ocr;
    } catch (error) {
      if (stale(gen)) {
        return;
      }
      if (getErrorCode(error) === "ocr.cancelled") {
        cancelled.value = true;
        return;
      }
      lastError.value = errMsg(error);
      result.value = null;
    } finally {
      if (!stale(gen)) {
        busy.value = false;
      }
    }
  }

  /** 硬取消后端识别并丢弃写回。 */
  async function cancelInFlight() {
    if (!busy.value) {
      return;
    }
    sessionGen += 1;
    busy.value = false;
    lastError.value = null;
    cancelled.value = true;
    try {
      await cancelRecognize();
    } catch {
      /* ignore */
    }
  }

  /** 识别页切换引擎：选回默认引擎就清掉临时值，之后在配置页改默认引擎才能自然生效；
   *  有图就立即重识别。引擎没配密钥时请求必然失败：不发请求，直接按识别失败处理，
   *  留出「重试」入口，也不保留上一个引擎的结果。 */
  async function switchEngine(id: string) {
    if (id === effectiveEngine.value) {
      return;
    }
    engineOverride.value = id === settings.activeEngine ? null : id;
    if (!hasImage.value) {
      return;
    }
    if (!settings.engineConfigured(id)) {
      result.value = null;
      cancelled.value = false;
      lastError.value = tr("errors.ocr.not_configured");
      return;
    }
    await runRecognize();
  }

  async function openFile() {
    if (busy.value) {
      warnBusyBlocked();
      return;
    }
    const selected = await open({
      multiple: false,
      filters: [
        {
          name: "Images",
          extensions: ["png", "jpg", "jpeg", "bmp", "gif", "webp"],
        },
      ],
    });
    if (!selected || Array.isArray(selected)) {
      return;
    }
    try {
      const staged = await stageImageFile(selected);
      await loadPath(staged);
    } catch (error) {
      lastError.value = errMsg(error);
    }
  }

  /** Web / Clipboard API：Blob 预览 + bytes 入库识别。 */
  async function pasteFromBlob(blob: Blob) {
    if (busy.value) {
      warnBusyBlocked();
      return;
    }
    try {
      if (blob.size > MAX_STAGE_BYTES) {
        lastError.value = tr("errors.ocr.image_too_large");
        return;
      }
      const buffer = await blob.arrayBuffer();
      if (buffer.byteLength > MAX_STAGE_BYTES) {
        lastError.value = tr("errors.ocr.image_too_large");
        return;
      }
      const bytes = Array.from(new Uint8Array(buffer));
      const staged = await stageImageBytes(bytes, extFromImageBlob(blob));
      const previewUrl = URL.createObjectURL(blob);
      await loadPath(staged, { displayUrl: previewUrl });
    } catch (error) {
      lastError.value = errMsg(error);
    }
  }

  /** 按钮/菜单：仅 Rust 读系统剪贴板（无 WebView 权限弹窗）。 */
  async function pasteImage() {
    if (busy.value) {
      warnBusyBlocked();
      return;
    }
    try {
      const staged = await saveClipboardImage();
      await loadPath(staged);
    } catch (error) {
      lastError.value = errMsg(error);
    }
  }

  async function openDroppedPaths(paths: string[]) {
    if (paths.length === 0) {
      return;
    }
    if (busy.value) {
      warnBusyBlocked();
      return;
    }
    const first = paths.find((p) => /\.(png|jpe?g|bmp|gif|webp)$/i.test(p));
    if (!first) {
      lastError.value = tr("errors.ocr.bad_image");
      return;
    }
    try {
      const staged = await stageImageFile(first);
      await loadPath(staged);
    } catch (error) {
      lastError.value = errMsg(error);
    }
  }

  async function rotateClockwise() {
    if (!imagePath.value || busy.value) {
      return;
    }
    const gen = sessionGen;
    busy.value = true;
    lastError.value = null;
    try {
      const next = await rotateImageOrientation(imagePath.value, 90);
      if (stale(gen)) {
        return;
      }
      imagePath.value = next;
      setDisplayUrl(convertFileSrc(next));
      result.value = null;
      highlightIndex.value = null;
      clearCopyLog();
      resetView();
      busy.value = false;
      await runRecognize();
    } catch (error) {
      if (stale(gen)) {
        return;
      }
      lastError.value = errMsg(error);
      busy.value = false;
    }
  }

  function toggleBoxes() {
    boxesVisible.value = !boxesVisible.value;
  }

  async function copyText(text: string): Promise<boolean> {
    if (!text) {
      return false;
    }
    await copyTextToClipboard(text);
    appendCopyLog(text);
    return true;
  }

  /** 释放在途识别与临时文件。关闭工具时由 session 调用，状态随 store 销毁。 */
  async function release() {
    sessionGen += 1;
    revokeDisplayUrl(imageUrl.value);
    imageUrl.value = null;
    useMessageStore().dismissByKey("ocr.lastError");
    try {
      await cancelRecognize();
    } catch {
      /* ignore */
    }
    try {
      await clearOcrTemp();
    } catch {
      /* ignore cleanup errors */
    }
  }

  /** 工具内「清除」：页面还挂着，状态原地归零。 */
  async function clear() {
    imagePath.value = null;
    result.value = null;
    highlightIndex.value = null;
    lastError.value = null;
    cancelled.value = false;
    busy.value = false;
    clearCopyLog();
    resetView();
    imageNaturalWidth.value = 0;
    imageNaturalHeight.value = 0;
    await release();
  }

  return {
    imagePath,
    imageUrl,
    result,
    busy,
    boxesVisible,
    highlightIndex,
    zoom,
    panX,
    panY,
    lastError,
    cancelled,
    imageNaturalWidth,
    imageNaturalHeight,
    revealIndex,
    revealSeq,
    copyLog,
    hasImage,
    words,
    fullText,
    engineOverride,
    effectiveEngine,
    setHighlight,
    revealWord,
    setZoom,
    zoomAt,
    zoomIn,
    zoomOut,
    fitToView,
    panBy,
    setImageSize,
    resetView,
    openFile,
    pasteImage,
    pasteFromBlob,
    openDroppedPaths,
    rotateClockwise,
    toggleBoxes,
    clear,
    release,
    runRecognize,
    switchEngine,
    cancelInFlight,
    copyText,
  };
});
