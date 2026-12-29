import { i18n } from "@/i18n";
import type {
  NavigationTarget,
  RunningTask,
  ToolActivity,
  ToolCommand,
} from "@/platform/toolTypes";
import { runStatusLabel } from "@/tools/scripts/runFormat";
import { useOcrStore } from "@/tools/ocr/ocrStore";

const { t } = i18n.global;

const FOREGROUND_ID = "foreground";
const BACKGROUND_ID = "background";
const QUEUE_PREFIX = "queue:";

/** OCR 工具会话：关闭时释放在途识别与临时文件；状态随 store 销毁（见 registry 的 stores）。 */
export const ocrSession = {
  async dispose(): Promise<void> {
    await useOcrStore().release();
  },
  /** 关闭工具只是取消识别，不必拦；退出应用时要点名 */
  exitWarnings(): string[] {
    const ocr = useOcrStore();
    const out: string[] = [];
    if (ocr.busy || ocr.backgroundBusy) {
      out.push(t("shell.exitConfirmOcr"));
    }
    // 暂停着的队列也在点名之列：没识别完的图退出后就没了
    const waiting = ocr.queueSummary.pending + ocr.queueSummary.running;
    if (waiting > 0) {
      out.push(t("shell.exitConfirmOcrQueue", { count: waiting }));
    }
    return out;
  },
};

/** 快速启动器里的命令，托盘菜单的识别动作也调它们：截图、识别图片、从剪贴板识别都不拉主窗口。 */
export const ocrCommands: ToolCommand[] = [
  {
    id: "screenshot",
    labelKey: "launcher.ocrScreenshot",
    background: true,
    // 动态引入：那个模块会一路引到路由和壳的 store，不能让 registry 在求值时绕回去
    run: async () => {
      const { startScreenshot } = await import("./screenshotFlow");
      await startScreenshot();
    },
  },
  {
    id: "recognize-files",
    labelKey: "launcher.ocrRecognizeFiles",
    background: true,
    run: () => useOcrStore().pickAndRecognize(),
  },
  {
    id: "recognize-clipboard",
    labelKey: "launcher.ocrRecognizeClipboard",
    background: true,
    run: () => useOcrStore().recognizeClipboard(),
  },
];

/** 活动面板、托盘状态、启动器顶部与「最近完成」都从这里取。 */
export const ocrActivity: ToolActivity = {
  running: () => {
    const ocr = useOcrStore();
    const out: RunningTask[] = [];
    if (ocr.busy) {
      out.push({
        id: FOREGROUND_ID,
        title: ocr.imageName || t("tools.ocr"),
        status: "running",
        startedAt: ocr.foregroundStartedAt ?? undefined,
      });
    }
    if (ocr.backgroundBusy) {
      out.push({
        id: BACKGROUND_ID,
        title: ocr.backgroundTitle || t("tools.ocr"),
        status: "running",
        startedAt: ocr.backgroundStartedAt ?? undefined,
      });
    }
    const index = ocr.queue.findIndex((item) => item.status === "running");
    const item = ocr.queue[index];
    if (item) {
      out.push({
        id: `${QUEUE_PREFIX}${item.id}`,
        title: t("ocr.queueRunningTitle", {
          index: index + 1,
          total: ocr.queue.length,
          name: item.name,
        }),
        status: "running",
        startedAt: item.startedAt,
      });
    }
    return out;
  },
  recent: () =>
    useOcrStore().recent.map((item) => ({
      id: item.id,
      title: item.title,
      status: item.status,
      durationMs: item.durationMs,
      note: item.note,
    })),
  open: async (task) => {
    const ocr = useOcrStore();
    const item = ocr.recent.find((candidate) => candidate.id === task.id);
    if (item) await ocr.openRecent(item);
    return { name: "page:ocr" } satisfies NavigationTarget;
  },
  cancel: (task) => {
    const ocr = useOcrStore();
    if (task.id === FOREGROUND_ID) return ocr.cancelInFlight();
    if (task.id === BACKGROUND_ID) return ocr.cancelBackground();
    return ocr.removeQueueItem(task.id.slice(QUEUE_PREFIX.length));
  },
  notify: {
    category: "ocr",
    text: (task) => ({ title: task.title, body: task.note ?? runStatusLabel(task.status) }),
  },
};
