import { computed, watch } from "vue";
import { defineStore } from "pinia";

import { tools } from "@/tools/registry";
import { i18n } from "@/i18n";
import { router } from "@/router";
import type { ActivityTask, FinishedTask, RunningTask } from "@/platform/toolTypes";
import { revealMainWindow } from "@/platform/mainWindow";
import { useNotificationStore } from "@/platform/notificationStore";
import { useToolSessionStore } from "@/platform/toolSessionStore";

export interface ActivityRow<Task extends ActivityTask = ActivityTask> {
  toolId: string;
  task: Task;
}

/** 应用里进行中的任务与刚结束的任务。壳按工具的 `activity` 声明拉取汇总：
 *  标题栏徽标、活动面板、托盘状态、启动器顶部与结束通知都读这一份。 */
export const useActivityStore = defineStore("activity", () => {
  const session = useToolSessionStore();
  const notifications = useNotificationStore();

  /** 工具没开会话时不去取：取了会把它已经销毁的 store 又建出来 */
  function rows(pick: "running"): ActivityRow<RunningTask>[];
  function rows(pick: "recent"): ActivityRow<FinishedTask>[];
  function rows(pick: "running" | "recent"): ActivityRow[] {
    const out: ActivityRow[] = [];
    for (const tool of tools) {
      if (!tool.activity || !session.isRunning(tool.id)) continue;
      const tasks = pick === "running" ? tool.activity.running() : tool.activity.recent();
      for (const task of tasks) out.push({ toolId: tool.id, task });
    }
    return out;
  }

  const running = computed(() => rows("running"));
  const recent = computed(() => rows("recent"));
  const count = computed(() => running.value.length);

  /** 托盘提示：有任务时带数量 */
  const trayTooltip = computed(() =>
    count.value > 0
      ? i18n.global.t("tray.runningMany", { count: count.value })
      : i18n.global.t("app.name"),
  );

  /** 显示主窗口并打开它：进行中的聚焦，已结束的看结果 */
  async function open(row: ActivityRow): Promise<void> {
    await revealMainWindow();
    await session.open(row.toolId);
    const target = await tools.find((tool) => tool.id === row.toolId)?.activity?.open(row.task);
    if (target) await router.push(target);
  }

  function cancel(row: ActivityRow<RunningTask>): Promise<void> {
    return (
      tools.find((tool) => tool.id === row.toolId)?.activity?.cancel(row.task) ?? Promise.resolve()
    );
  }

  // 结束通知只看新出现的「最近完成」；取消的不发
  const seen = new Set<string>();
  watch(
    recent,
    (rows) => {
      const live = new Set<string>();
      for (const row of rows) {
        const key = `${row.toolId}:${row.task.id}:${row.task.detail ?? ""}`;
        live.add(key);
        if (seen.has(key)) continue;
        seen.add(key);
        onFinished(row);
      }
      // 滚出「最近完成」的不再记着，免得越积越多
      for (const key of seen) {
        if (!live.has(key)) seen.delete(key);
      }
    },
    { immediate: true },
  );

  function onFinished(row: ActivityRow<FinishedTask>): void {
    const spec = tools.find((tool) => tool.id === row.toolId)?.activity?.notify;
    if (!spec || row.task.status === "cancelled") return;
    const { title, body } = spec.text(row.task);
    void notifications.background(spec.category, title, body);
  }

  return { running, recent, count, trayTooltip, open, cancel };
});
