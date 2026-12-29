import { i18n } from "@/i18n";
import type {
  ActivityTask,
  NavigationTarget,
  ToolActivity,
  ToolCommand,
} from "@/platform/toolTypes";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { runDetailText, runStatusLabel } from "@/tools/scripts/runFormat";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";

/** 关闭会丢的东西：未保存的草稿、运行中的脚本。
 *  主窗口退出保护与启动器的「关闭工具」共用。调用时才取 store：脚本工具关闭时
 *  其 store 会被销毁重建，提前持有会读到旧实例。 */
export function scriptCloseReasons(): string[] {
  const doc = useScriptDocStore();
  const run = useScriptRunStore();
  const runningCount = run.runningIds.length;
  return [
    doc.dirty ? i18n.global.t("shell.closeConfirmUnsaved") : null,
    runningCount === 1
      ? i18n.global.t("shell.closeConfirmRunning")
      : runningCount > 1
        ? i18n.global.t("shell.closeConfirmRunningMany", { count: runningCount })
        : null,
  ].filter((reason): reason is string => reason !== null);
}

const SCRIPT_ID_PREFIX = "script:";

function scriptIdOf(task: ActivityTask): number {
  return Number(task.id.slice(SCRIPT_ID_PREFIX.length));
}

function nameOf(scriptId: number): string {
  return useScriptsStore().list.find((item) => item.id === scriptId)?.name ?? `#${scriptId}`;
}

/** 活动面板、托盘状态、启动器顶部与「最近完成」都从这里取；壳按工具拉取，脚本工具不往外推。 */
export const scriptsActivity: ToolActivity = {
  running: () => {
    const run = useScriptRunStore();
    return run.runningIds.map((scriptId) => ({
      id: `${SCRIPT_ID_PREFIX}${scriptId}`,
      title: nameOf(scriptId),
      status: "running",
      startedAt: run.stateOf(scriptId).startedAt ?? undefined,
    }));
  },
  recent: () =>
    useScriptRunStore().recent.map((task) => ({ ...task, title: nameOf(scriptIdOf(task)) })),
  /** 被别的脚本的未保存改动拦下时去的是那一稿的编辑页 */
  open: async (task) => {
    const scriptId = scriptIdOf(task);
    const landed = await useScriptsStore().requestFocus(scriptId, task.detail ?? null);
    return { name: "page:scripts.editor", params: { scriptId: landed } } satisfies NavigationTarget;
  },
  cancel: (task) => useScriptRunStore().cancel(scriptIdOf(task)),
  notify: {
    category: "script",
    text: (task) => ({
      title: nameOf(scriptIdOf(task)),
      body: `${runStatusLabel(task.status)} · ${runDetailText(task.status, task.exitCode ?? null, task.durationMs ?? 0)}`,
    }),
  },
};

/** 快速启动器里的命令：落到列表页后由那一页执行一次。 */
export const scriptsCommands: ToolCommand[] = [
  {
    id: "new-script",
    labelKey: "launcher.newScript",
    run: () => {
      useScriptsStore().pendingListAction = "create";
      return { name: "page:scripts.list" } satisfies NavigationTarget;
    },
  },
  {
    id: "import-script",
    labelKey: "launcher.importScript",
    run: () => {
      useScriptsStore().pendingListAction = "import";
      return { name: "page:scripts.list" } satisfies NavigationTarget;
    },
  },
];

/** 脚本库会话：关闭时取消所有在跑的脚本；状态随 store 销毁（见 registry 的 stores）。 */
export const scriptsSession = {
  async dispose(): Promise<void> {
    const run = useScriptRunStore();
    if (run.runningIds.length > 0) {
      await run.cancelAll().catch(() => {
        /* ignore */
      });
    }
  },
  closeWarnings: scriptCloseReasons,
};
