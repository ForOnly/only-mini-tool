import { convertFileSrc } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { computed, ref } from "vue";
import { defineStore } from "pinia";

import { writeTextFile } from "@/api/files";
import {
  cancelRecognize,
  clearOcrTemp,
  getOcrHistory,
  listImageFiles,
  recognizeImage,
  rotateImageOrientation,
  saveClipboardImage,
  stageImageBytes,
  stageImageFile,
} from "@/api/ocr";
import type { OcrHistoryEntry, OcrHistorySource, OcrOutcome, OcrResult } from "@/api/types";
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

export type QueueStatus = "pending" | "running" | "done" | "failed";

export interface QueueItem {
  id: string;
  path: string;
  name: string;
  status: QueueStatus;
  /** 开始识别的时间，活动面板拿它算已用时 */
  startedAt?: number;
  error: string | null;
  result: OcrResult | null;
  historyId: number | null;
}

/** 最近完成的一条识别，给活动面板与通知用；只留本次运行期间的 */
export interface OcrRecentItem {
  id: string;
  title: string;
  status: "completed" | "failed";
  durationMs: number;
  historyId: number | null;
  /** 结束时的一句话（识别出多少字、失败原因） */
  note?: string;
  /** 这条结果用的引擎、临时文件与来源：历史库关着时，点开只能靠它们找回 */
  engine?: string;
  path?: string;
  source?: OcrHistorySource;
}

const ZOOM_MIN = 0.1;
const ZOOM_MAX = 5;
/** 粘贴/字节入库上限（与后端 stage_image_bytes 一致）。 */
const MAX_STAGE_BYTES = 8 * 1024 * 1024;
const COPY_LOG_MAX = 50;
const RECENT_MAX = 20;
const IMAGE_EXT = /\.(png|jpe?g|bmp|gif|webp)$/i;
const IMAGE_FILTER = { name: "Images", extensions: ["png", "jpg", "jpeg", "bmp", "gif", "webp"] };

function tr(key: string, params?: Record<string, unknown>): string {
  return String(i18n.global.t(key, params ?? {}));
}

function errMsg(error: unknown): string {
  return formatAppError(error, tr);
}

function revokeDisplayUrl(url: string | null) {
  if (url && url.startsWith("blob:")) {
    URL.revokeObjectURL(url);
  }
}

function uid(): string {
  return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

function baseName(path: string): string {
  const normalized = path.replace(/\\/g, "/");
  return normalized.slice(normalized.lastIndexOf("/") + 1) || path;
}

/** 时间戳文件名用：20261217-1530 */
function stamp(): string {
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}`;
}

/** Windows 文件名里不能有的字符换成下划线 */
function safeName(name: string): string {
  return name.replace(/[\\/:*?"<>|]/g, "_").trim() || "result";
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
  /** 这张图怎么来的：进识别历史时记下 */
  const imageSource = ref<OcrHistorySource>("file");
  /** 这张图最近一次识别入库的行；历史库关着或还没识别过为 null */
  const historyId = ref<number | null>(null);
  /** 图的名字（原文件名，粘贴与截图另起），导出与活动面板用 */
  const imageName = ref("");
  /** 识别中已用的毫秒数 */
  const elapsedMs = ref(0);
  /** 后台识别（截图浮层、托盘动作）在进行：不占画布，同样占着单飞闸门 */
  const backgroundBusy = ref(false);
  const backgroundTitle = ref("");
  /** 两次识别各自的开跑时间，活动面板拿它算已用时 */
  const foregroundStartedAt = ref<number | null>(null);
  const backgroundStartedAt = ref<number | null>(null);

  /** 识别页临时切换的引擎，只对本次打开生效；null = 用配置里的默认引擎。
   *  随工具关闭一起销毁，不写设置。 */
  const engineOverride = ref<string | null>(null);
  const settings = useOcrSettingsStore();
  const effectiveEngine = computed(() => engineOverride.value ?? settings.activeEngine);

  /** 关闭/清除/取消时递增，丢弃进行中的识别写回。 */
  let sessionGen = 0;
  let elapsedTimer: ReturnType<typeof setInterval> | null = null;

  const hasImage = computed(() => !!imagePath.value);
  const words = computed(() => result.value?.words ?? []);
  const fullText = computed(() => result.value?.text ?? "");

  const queue = ref<QueueItem[]>([]);
  const queuePaused = ref(false);
  const recent = ref<OcrRecentItem[]>([]);
  let pumping = false;
  /** 「全部取消」之后，被取消的那一张要拿掉而不是退回等待 */
  let cancelQueueWhenCancelled = false;
  let removeWhenCancelled: string | null = null;

  /** 队列里有等着或正在识别的图：这时前台的识别动作先让路 */
  const queueActive = computed(
    () =>
      queue.value.some((item) => item.status === "running") ||
      (!queuePaused.value && queue.value.some((item) => item.status === "pending")),
  );
  const queueSummary = computed(() => {
    const out = { total: queue.value.length, pending: 0, running: 0, done: 0, failed: 0 };
    for (const item of queue.value) out[item.status] += 1;
    return out;
  });

  function stale(gen: number): boolean {
    return gen !== sessionGen;
  }

  function warnBusyBlocked() {
    useMessageStore().warning(tr("ocr.busyBlocked"));
  }

  /** 前台动作的前置检查：识别中或队列在跑就提示并返回 true。 */
  function blocked(): boolean {
    if (busy.value || backgroundBusy.value || queueActive.value) {
      warnBusyBlocked();
      return true;
    }
    return false;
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
      id: uid(),
      text,
      at: Date.now(),
    };
    copyLog.value = [entry, ...copyLog.value].slice(0, COPY_LOG_MAX);
  }

  function rememberRecent(item: Omit<OcrRecentItem, "id">) {
    recent.value = [{ id: uid(), ...item }, ...recent.value].slice(0, RECENT_MAX);
  }

  /** 这张图最近一次的后台结果；重识别、换引擎都会新增一条，这里取最新的 */
  function latestRecentFor(path: string): OcrRecentItem | undefined {
    return recent.value.find((item) => item.path === path);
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

  function startElapsed() {
    stopElapsed();
    const startedAt = Date.now();
    elapsedMs.value = 0;
    elapsedTimer = setInterval(() => {
      elapsedMs.value = Date.now() - startedAt;
    }, 250);
  }

  function stopElapsed() {
    if (elapsedTimer !== null) {
      clearInterval(elapsedTimer);
      elapsedTimer = null;
    }
  }

  async function loadPath(
    path: string,
    options: {
      autoRecognize?: boolean;
      displayUrl?: string;
      source?: OcrHistorySource;
      name?: string;
    } = {},
  ) {
    const { autoRecognize = true, displayUrl, source = "file", name } = options;
    imagePath.value = path;
    setDisplayUrl(displayUrl ?? convertFileSrc(path));
    imageSource.value = source;
    imageName.value = name ?? baseName(path);
    historyId.value = null;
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
    if (queueActive.value || backgroundBusy.value) {
      warnBusyBlocked();
      return;
    }
    const gen = sessionGen;
    busy.value = true;
    foregroundStartedAt.value = Date.now();
    lastError.value = null;
    cancelled.value = false;
    startElapsed();
    const startedAt = Date.now();
    try {
      const outcome: OcrOutcome = await recognizeImage(
        imagePath.value,
        engineOverride.value ?? undefined,
        imageSource.value,
      );
      if (stale(gen)) {
        return;
      }
      result.value = outcome.result;
      historyId.value = outcome.historyId ?? null;
      useMessageStore().success(tr("ocr.success"));
      rememberRecent({
        title: imageName.value,
        status: "completed",
        durationMs: Date.now() - startedAt,
        historyId: historyId.value,
        path: imagePath.value,
        source: imageSource.value,
        engine: outcome.result.engine,
      });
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
      rememberRecent({
        title: imageName.value,
        status: "failed",
        durationMs: Date.now() - startedAt,
        historyId: null,
        note: lastError.value,
        path: imagePath.value,
        source: imageSource.value,
        engine: effectiveEngine.value,
      });
    } finally {
      stopElapsed();
      if (!stale(gen)) {
        busy.value = false;
      }
      // 前台腾出了单飞的闸门，等着的队列接着跑
      void pump();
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
    stopElapsed();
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

  /** 多张图排进队列；只有一张时直接打开。文件夹展开成里面的图片。 */
  async function openPaths(paths: string[]): Promise<void> {
    if (paths.length === 0) {
      return;
    }
    if (blocked()) {
      return;
    }
    const files: string[] = [];
    for (const path of paths) {
      if (IMAGE_EXT.test(path)) {
        files.push(path);
        continue;
      }
      // 不是图片的路径按文件夹试；打不开（既不是图片也不是文件夹）就跳过
      const inside = await listImageFiles(path).catch(() => [] as string[]);
      files.push(...inside);
    }
    if (files.length === 0) {
      lastError.value = tr("errors.ocr.bad_image");
      return;
    }
    try {
      if (files.length === 1) {
        await loadPath(await stageImageFile(files[0]));
        return;
      }
      const items = await Promise.all(
        files.map(async (file) => ({ path: await stageImageFile(file), name: baseName(file) })),
      );
      await enqueue(items);
    } catch (error) {
      lastError.value = errMsg(error);
    }
  }

  async function openFile() {
    if (blocked()) {
      return;
    }
    const selected = await open({ multiple: true, filters: [IMAGE_FILTER] });
    if (!selected) {
      return;
    }
    await openPaths(Array.isArray(selected) ? selected : [selected]);
  }

  /** 托盘菜单的「识别图片…」：选一张在后台识别，多张进队列；主窗口不用出面 */
  async function pickAndRecognize(): Promise<void> {
    const selected = await open({
      multiple: true,
      title: tr("launcher.ocrRecognizeFiles"),
      filters: [IMAGE_FILTER],
    });
    if (!selected) {
      return;
    }
    const files = Array.isArray(selected) ? selected : [selected];
    const staged = await Promise.all(
      files.map(async (file) => ({ path: await stageImageFile(file), name: baseName(file) })),
    );
    if (staged.length === 1) {
      await recognizeInBackground(staged[0].path, "file", staged[0].name);
      return;
    }
    await enqueue(staged);
  }

  /** 托盘菜单的「从剪贴板识别」：同样不动画布 */
  async function recognizeClipboard(): Promise<void> {
    const staged = await saveClipboardImage();
    await recognizeInBackground(staged, "paste", tr("ocr.pastedName"));
  }

  /** 不动画布的识别：结果浮层、托盘里的识别走这里，只进历史库与活动面板。
   *  和前台、队列共用后端的单飞闸门，被挡住时抛 ocr.busy。
   *  `engine` 不传由后端用已保存的默认引擎——识别页的临时引擎只管画布上那张图，不带到这里；
   *  `autoCopy`：出了文字就放进剪贴板。 */
  async function recognizeInBackground(
    path: string,
    source: OcrHistorySource,
    title: string,
    options: { engine?: string; autoCopy?: boolean } = {},
  ): Promise<OcrOutcome> {
    if (busy.value || backgroundBusy.value || queueActive.value) {
      throw { code: "ocr.busy" };
    }
    const gen = sessionGen;
    backgroundBusy.value = true;
    backgroundTitle.value = title;
    backgroundStartedAt.value = Date.now();
    const startedAt = Date.now();
    try {
      const outcome = await recognizeImage(path, options.engine, source);
      const text = outcome.result.text;
      let copied = false;
      if (options.autoCopy && text) {
        copied = await copyTextToClipboard(text).then(
          () => true,
          (err: unknown) => {
            // 复制失败不算识别失败：结果还在，浮层与活动面板里都有「复制」
            useMessageStore().report(err);
            return false;
          },
        );
      }
      if (!stale(gen)) {
        const count = text.replace(/\s/g, "").length;
        rememberRecent({
          title,
          status: "completed",
          durationMs: Date.now() - startedAt,
          historyId: outcome.historyId ?? null,
          note: tr(copied ? "ocr.notifyCharsCopied" : "ocr.notifyChars", { count }),
          engine: outcome.result.engine,
          path,
          source,
        });
      }
      return outcome;
    } catch (error) {
      if (!stale(gen) && getErrorCode(error) !== "ocr.cancelled") {
        rememberRecent({
          title,
          status: "failed",
          durationMs: Date.now() - startedAt,
          historyId: null,
          note: errMsg(error),
          engine: options.engine,
          path,
          source,
        });
      }
      throw error;
    } finally {
      backgroundBusy.value = false;
      void pump();
    }
  }

  async function cancelBackground() {
    try {
      await cancelRecognize();
    } catch {
      /* ignore */
    }
  }

  async function openFolder() {
    if (blocked()) {
      return;
    }
    const selected = await open({ directory: true, multiple: false });
    if (!selected || Array.isArray(selected)) {
      return;
    }
    await openPaths([selected]);
  }

  /** Web / Clipboard API：Blob 预览 + bytes 入库识别。超过上限的大图改走系统剪贴板读取。 */
  async function pasteFromBlob(blob: Blob) {
    if (blocked()) {
      return;
    }
    if (blob.size > MAX_STAGE_BYTES) {
      await pasteImage();
      return;
    }
    try {
      const buffer = await blob.arrayBuffer();
      if (buffer.byteLength > MAX_STAGE_BYTES) {
        await pasteImage();
        return;
      }
      const bytes = Array.from(new Uint8Array(buffer));
      const staged = await stageImageBytes(bytes, extFromImageBlob(blob));
      const previewUrl = URL.createObjectURL(blob);
      await loadPath(staged, {
        displayUrl: previewUrl,
        source: "paste",
        name: tr("ocr.pastedName"),
      });
    } catch (error) {
      lastError.value = errMsg(error);
    }
  }

  /** 按钮/菜单：仅 Rust 读系统剪贴板（无 WebView 权限弹窗）。 */
  async function pasteImage() {
    if (blocked()) {
      return;
    }
    try {
      const staged = await saveClipboardImage();
      await loadPath(staged, { source: "paste", name: tr("ocr.pastedName") });
    } catch (error) {
      lastError.value = errMsg(error);
    }
  }

  /** 截图得到的临时图，按截图来源记历史 */
  async function loadScreenshot(path: string) {
    if (blocked()) {
      return;
    }
    await loadPath(path, { source: "screenshot", name: tr("ocr.screenshotName") });
  }

  async function rotateBy(degrees: 90 | 270) {
    if (!imagePath.value || blocked()) {
      return;
    }
    const gen = sessionGen;
    busy.value = true;
    lastError.value = null;
    try {
      const next = await rotateImageOrientation(imagePath.value, degrees);
      if (stale(gen)) {
        return;
      }
      imagePath.value = next;
      setDisplayUrl(convertFileSrc(next));
      result.value = null;
      historyId.value = null;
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

  function rotateClockwise() {
    return rotateBy(90);
  }

  function rotateCounterClockwise() {
    return rotateBy(270);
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

  // ---- 识别历史 ----

  /** 打开一条历史：图与当时的识别结果一起显示，不重新识别 */
  function showHistoryEntry(entry: OcrHistoryEntry) {
    if (blocked()) {
      return;
    }
    imagePath.value = entry.imagePath;
    setDisplayUrl(convertFileSrc(entry.imagePath));
    imageSource.value = entry.source;
    imageName.value = `${tr("ocr.historyEntryName")}-${entry.id}`;
    historyId.value = entry.id;
    result.value = { engine: entry.engine, words: entry.words, text: entry.text };
    highlightIndex.value = null;
    lastError.value = null;
    cancelled.value = false;
    clearCopyLog();
    resetView();
  }

  /** 活动面板点开一条最近完成的后台识别：结果进画布与结果面板，不重新识别 */
  async function openRecent(item: OcrRecentItem): Promise<void> {
    // 默认引擎是哪个要拿配置比；配置还没取过（工具没进过页面）就先取
    if (settings.engines.length === 0) {
      await settings.load();
    }
    engineOverride.value =
      item.engine && item.engine !== settings.activeEngine ? item.engine : null;
    if (item.historyId != null) {
      showHistoryEntry(await getOcrHistory(item.historyId));
      return;
    }
    // 历史库关着（或识别失败没入库）：临时文件还在就摆出来，失败的连原因一起
    if (!item.path) {
      return;
    }
    await loadPath(item.path, { autoRecognize: false, source: item.source, name: item.title });
    lastError.value = item.status === "failed" ? (item.note ?? null) : null;
  }

  // ---- 导出 ----

  /** 结果面板「保存」：纯文本，或带图名的 Markdown。默认文件名取图片名加时间。 */
  async function exportResult(kind: "txt" | "md"): Promise<boolean> {
    const text = fullText.value;
    if (!text) {
      return false;
    }
    try {
      const target = await save({
        defaultPath: `${safeName(imageName.value)}-${stamp()}.${kind}`,
        filters: [{ name: kind === "md" ? "Markdown" : "Text", extensions: [kind] }],
      });
      if (!target) {
        return false;
      }
      const eol = kind === "md" ? "\n" : "\r\n";
      const body =
        kind === "md"
          ? [`# ${imageName.value}`, "", text].join(eol) + eol
          : text.replace(/\r?\n/g, eol) + eol;
      await writeTextFile(target, body);
      useMessageStore().success(tr("ocr.exported"));
      return true;
    } catch (error) {
      lastError.value = errMsg(error);
      return false;
    }
  }

  /** 批量导出：合并成一个文件（每张一段），或选个目录逐张写同名 .txt */
  async function exportQueue(mode: "merged" | "separate"): Promise<boolean> {
    const done = queue.value.filter((item) => item.status === "done" && item.result?.text);
    if (done.length === 0) {
      return false;
    }
    try {
      const textOf = (item: QueueItem) => (item.result?.text ?? "").replace(/\r?\n/g, "\r\n");
      if (mode === "merged") {
        const target = await save({
          defaultPath: `${tr("ocr.queueExportName")}-${stamp()}.txt`,
          filters: [{ name: "Text", extensions: ["txt"] }],
        });
        if (!target) {
          return false;
        }
        await writeTextFile(
          target,
          done.map((item) => `${item.name}\r\n${textOf(item)}`).join("\r\n\r\n") + "\r\n",
        );
      } else {
        const dir = await open({
          directory: true,
          multiple: false,
          title: tr("ocr.exportPickDir"),
        });
        if (!dir || Array.isArray(dir)) {
          return false;
        }
        for (const item of done) {
          await writeTextFile(`${dir}\\${safeName(item.name)}.txt`, textOf(item) + "\r\n");
        }
      }
      useMessageStore().success(tr("ocr.exported"));
      return true;
    } catch (error) {
      lastError.value = errMsg(error);
      return false;
    }
  }

  // ---- 图片队列 ----

  /** 已经拷进临时目录的图排进队列，按顺序一张一张识别 */
  async function enqueue(items: { path: string; name?: string }[]): Promise<void> {
    queue.value.push(
      ...items.map((item): QueueItem => ({
        id: uid(),
        path: item.path,
        name: item.name ?? baseName(item.path),
        status: "pending",
        error: null,
        result: null,
        historyId: null,
      })),
    );
    queuePaused.value = false;
    // 不等队列跑完：调用方只负责把图放进去
    void pump();
  }

  /** 串行调度：一次一张，走的是和前台同一个单飞闸门。前台在识别时先退出，等它结束后再来。 */
  async function pump(): Promise<void> {
    if (pumping) {
      return;
    }
    pumping = true;
    let processed = 0;
    try {
      while (!queuePaused.value) {
        const item = queue.value.find((candidate) => candidate.status === "pending");
        if (!item) {
          break;
        }
        if (busy.value || backgroundBusy.value) {
          return;
        }
        item.status = "running";
        item.startedAt = Date.now();
        try {
          const outcome = await recognizeImage(
            item.path,
            engineOverride.value ?? undefined,
            "batch",
          );
          item.status = "done";
          item.result = outcome.result;
          item.historyId = outcome.historyId ?? null;
        } catch (error) {
          if (getErrorCode(error) === "ocr.cancelled") {
            if (cancelQueueWhenCancelled) {
              queue.value = queue.value.filter((candidate) => candidate.id !== item.id);
            } else if (removeWhenCancelled === item.id) {
              queue.value = queue.value.filter((candidate) => candidate.id !== item.id);
              removeWhenCancelled = null;
            } else {
              item.status = "pending";
              item.startedAt = undefined;
            }
            continue;
          }
          item.status = "failed";
          item.error = errMsg(error);
        } finally {
          cancelQueueWhenCancelled = false;
        }
        processed += 1;
      }
      const summary = queueSummary.value;
      // 整队跑完才汇总；暂停或被取消打断的不算完成
      if (processed > 0 && !queuePaused.value && summary.pending === 0) {
        const failed = summary.failed;
        rememberRecent({
          title: tr("ocr.recentBatch", { total: summary.done + failed }),
          status: failed > 0 ? "failed" : "completed",
          durationMs: 0,
          historyId: null,
          note: tr("ocr.queueDone", { done: summary.done, failed }),
        });
        useMessageStore().success(tr("ocr.queueDone", { done: summary.done, failed }));
      }
    } finally {
      pumping = false;
    }
  }

  function pauseQueue() {
    queuePaused.value = true;
  }

  function resumeQueue() {
    queuePaused.value = false;
    void pump();
  }

  /** 全部取消：没开始的直接拿掉，正在识别的那一张取消后也拿掉；已经完成的留着可看 */
  async function cancelQueue() {
    queuePaused.value = false;
    queue.value = queue.value.filter((item) => item.status !== "pending");
    const running = queue.value.some((item) => item.status === "running");
    cancelQueueWhenCancelled = running;
    if (!running) {
      return;
    }
    try {
      await cancelRecognize();
    } catch {
      /* ignore */
    }
  }

  function removeQueueItem(id: string) {
    const item = queue.value.find((candidate) => candidate.id === id);
    if (!item) {
      return;
    }
    if (item.status === "running") {
      removeWhenCancelled = id;
      void cancelRecognize().catch(() => undefined);
      return;
    }
    queue.value = queue.value.filter((candidate) => candidate.id !== id);
  }

  function retryQueueItem(id: string) {
    const item = queue.value.find((candidate) => candidate.id === id);
    if (!item || item.status === "running") {
      return;
    }
    item.status = "pending";
    item.error = null;
    queuePaused.value = false;
    void pump();
  }

  /** 点队列里的某张：画布与结果面板切到它，不重新识别 */
  function showQueueItem(id: string) {
    const item = queue.value.find((candidate) => candidate.id === id);
    if (!item || busy.value) {
      return;
    }
    imagePath.value = item.path;
    setDisplayUrl(convertFileSrc(item.path));
    imageSource.value = "batch";
    imageName.value = item.name;
    historyId.value = item.historyId;
    result.value = item.result;
    highlightIndex.value = null;
    lastError.value = item.status === "failed" ? item.error : null;
    cancelled.value = false;
    clearCopyLog();
    resetView();
  }

  /** 释放在途识别与临时文件。关闭工具时由 session 调用，状态随 store 销毁。 */
  async function release() {
    sessionGen += 1;
    stopElapsed();
    revokeDisplayUrl(imageUrl.value);
    imageUrl.value = null;
    useMessageStore().dismissByKey("ocr.lastError");
    cancelQueueWhenCancelled = true;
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
    historyId.value = null;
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
    imageSource,
    historyId,
    imageName,
    elapsedMs,
    backgroundBusy,
    backgroundTitle,
    foregroundStartedAt,
    backgroundStartedAt,
    engineOverride,
    effectiveEngine,
    queue,
    queuePaused,
    queueActive,
    queueSummary,
    recent,
    hasImage,
    words,
    fullText,
    blocked,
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
    openFolder,
    openPaths,
    pickAndRecognize,
    recognizeClipboard,
    recognizeInBackground,
    cancelBackground,
    pasteImage,
    pasteFromBlob,
    loadScreenshot,
    rotateClockwise,
    rotateCounterClockwise,
    toggleBoxes,
    clear,
    release,
    runRecognize,
    switchEngine,
    cancelInFlight,
    copyText,
    showHistoryEntry,
    openRecent,
    latestRecentFor,
    exportResult,
    exportQueue,
    enqueue,
    pauseQueue,
    resumeQueue,
    cancelQueue,
    removeQueueItem,
    retryQueueItem,
    showQueueItem,
  };
});
