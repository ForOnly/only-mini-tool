import { emitTo, type UnlistenFn } from "@tauri-apps/api/event";
import { computed, ref, watch } from "vue";
import { isNavigationFailure, NavigationFailureType } from "vue-router";
import { defineStore } from "pinia";

import type { LauncherCommand } from "@/api/types";
import { useUpdaterStore } from "@/composables/updaterStore";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { i18n } from "@/i18n";
import { useActivityStore } from "@/platform/activityStore";
import { onInterWindowEvent } from "@/platform/events";
import { hotkeyLabel } from "@/platform/hotkeys";
import {
  DEFAULT_GROUP_LIMIT,
  type LauncherItem,
  LAUNCHER_GROUP_LIMIT_KEY,
  parseGroupLimit,
} from "@/platform/launcherProtocol";
import { revealMainWindow } from "@/platform/mainWindow";
import { useNotificationStore } from "@/platform/notificationStore";
import {
  ensureLauncher,
  getLauncher,
  LAUNCHER_LABEL,
  toggleLauncher,
} from "@/platform/quickLauncher";
import { useScriptDirectoryStore } from "@/platform/scriptDirectoryStore";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { router, toolEntryPath } from "@/router";
import { settingsIndex, isSettingsSection } from "@/settings/sections";
import { useMessageStore } from "@/composables/messageStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { tools } from "@/tools/registry";
import { formatAppError } from "@/utils/error";

const { t } = i18n.global;

/** 顶部最多列几条运行中的任务 */
const RUNNING_LIMIT = 3;
const SCRIPT_TOOL = "scripts";

/** 快速启动器：条目在这里汇总，选定的指令也在这里执行。
 *  `dispatch` 是全应用共用的指令入口：全局快捷键、托盘菜单、标题栏按钮和启动器小窗发出的指令都走它。
 *  启动器窗口只管输入与选择，不直接碰任何工具。 */
export const useLauncherStore = defineStore("launcher", () => {
  const activity = useActivityStore();
  const directory = useScriptDirectoryStore();
  const session = useToolSessionStore();

  /** 「全部」下每种类型默认露几条（设置 → 通用里改），记在本机；0 表示不限 */
  const groupLimitPref = usePersistedRef(LAUNCHER_GROUP_LIMIT_KEY, String(DEFAULT_GROUP_LIMIT));

  const sections = computed(() => settingsIndex(t));
  const items = computed<LauncherItem[]>(() => {
    const out: LauncherItem[] = [];
    for (const row of activity.running.slice(0, RUNNING_LIMIT)) {
      out.push({
        id: `running:${row.toolId}:${row.task.id}`,
        group: "running",
        title: row.task.title,
        description: t("launcher.openRunning"),
        command: { kind: "openTask", toolId: row.toolId, taskId: row.task.id },
      });
    }
    const runningScripts = new Set(
      activity.running.filter((row) => row.toolId === SCRIPT_TOOL).map((row) => row.task.id),
    );
    // 清单本身按最近活动排好，固定的在前；这里只是把它摊平
    for (const script of directory.list) {
      out.push({
        id: `script:${script.id}`,
        group: "script",
        title: script.name,
        description: script.description || undefined,
        keywords: [script.languageId],
        pinned: script.pinned,
        hotkey: script.hotkey ? hotkeyLabel(script.hotkey) : undefined,
        busy: runningScripts.has(`script:${script.id}`),
        command: { kind: "openScript", scriptId: script.id },
        alt: { kind: "runScript", scriptId: script.id },
      });
    }
    for (const tool of tools) {
      out.push({
        id: `tool:${tool.id}`,
        group: "tool",
        title: t(tool.labelKey),
        description: tool.descriptionKey ? t(tool.descriptionKey) : undefined,
        command: { kind: "tool", toolId: tool.id },
      });
    }
    out.push({
      id: "command:shell:check-update",
      group: "command",
      title: t("launcher.checkUpdate"),
      command: { kind: "command", toolId: null, commandId: "check-update" },
    });
    for (const tool of tools) {
      for (const command of tool.commands ?? []) {
        out.push({
          id: `command:${tool.id}:${command.id}`,
          group: "command",
          title: t(command.labelKey),
          keywords: command.keywordsKey ? [t(command.keywordsKey)] : undefined,
          command: { kind: "command", toolId: tool.id, commandId: command.id },
        });
      }
    }
    for (const section of sections.value) {
      out.push({
        id: `settings:${section.id}`,
        group: "settings",
        title: section.title,
        keywords: section.keywords,
        command: { kind: "settings", section: section.id },
      });
    }
    return out;
  });

  /** 带上次参数后台运行。必填没填、它已经在跑、或开跑后失败（比如运行时不可用），
   *  就显示主窗口并进入它的运行模式，让该处理的东西就在眼前。 */
  async function runScript(scriptId: number): Promise<void> {
    if (!directory.list.some((item) => item.id === scriptId)) return;
    await session.ensure(SCRIPT_TOOL);
    const started = await useScriptsStore().startInBackground(scriptId, (err: unknown) => {
      // 开跑就失败（比如运行时不可用）：把人带到它的运行模式，不重跑。
      // 原因等叫完再报：人没被叫回来的话它也常驻，不然人回来只剩「聚焦失败」，不知道脚本为什么没跑
      void focusScript(scriptId, "runPanel").then(
        () => useMessageStore().report(err),
        (focusErr: unknown) => {
          useMessageStore().report(focusErr, { duration: 0 });
          useMessageStore().report(err, { duration: 0 });
        },
      );
    });
    if (!started) await focusScript(scriptId, "runPanel");
  }

  /** 后台运行未启动时才切到运行面板，普通打开沿用脚本列表的编辑入口。 */
  async function focusScript(
    scriptId: number,
    mode: "editor" | "runPanel" = "editor",
  ): Promise<void> {
    if (!directory.list.some((item) => item.id === scriptId)) return;
    await revealMainWindow();
    await session.open(SCRIPT_TOOL);
    const scripts = useScriptsStore();
    // 编辑页里压着别的脚本的未保存改动时它不换过去（会提示），去的是那一稿的编辑页
    const landed =
      mode === "runPanel"
        ? await scripts.requestFocus(scriptId)
        : await scripts.openEditor(scriptId);
    await router.push({ name: "page:scripts.editor", params: { scriptId: landed } });
  }

  async function runCommand(toolId: string | null, commandId: string): Promise<void> {
    // 呼出启动器不用带出主窗口：收在托盘里时也能只开小窗
    if (toolId === null && commandId === "launcher") {
      await toggle();
      return;
    }
    const tool = toolId === null ? null : tools.find((item) => item.id === toolId);
    const command = tool?.commands?.find((item) => item.id === commandId);
    if (tool && command?.background) {
      // 后台命令（截图识别这类）不把主窗口拉到前台：人还在别的窗口里
      await session.ensure(tool.id);
      try {
        await command.run();
      } catch (err) {
        // 失败时人多半不在主窗口：应用内提示之外补一条通知。
        // 通知发不出去（开关关着）时提示常驻：它是这次失败唯一的记录
        // 通知这一步自己抛错也不该吞掉原始错误：按没发出去处理
        const notified = await useNotificationStore()
          .push(tool.activity?.notify?.category ?? null, t(tool.labelKey), formatAppError(err, t))
          .catch(() => false);
        if (notified) {
          useMessageStore().report(err);
        } else {
          useMessageStore().report(err, { duration: 0 });
        }
      }
      return;
    }
    if (toolId === null) {
      if (commandId === "check-update") {
        await openSettings("about");
        void useUpdaterStore().check();
      }
      return;
    }
    // 不认识的直接忽略，不把主窗口叫出来
    if (!tool || !command) return;
    await revealMainWindow();
    await session.open(tool.id);
    const target = await command.run();
    if (target) await router.push(target);
  }

  const settingsJump = ref(0);

  /** 进系统设置并滚到某一分区；分区不认识就停在页首 */
  async function openSettings(section: string | null): Promise<void> {
    await revealMainWindow();
    const result = await router.push({
      name: "settings",
      query: section && isSettingsSection(section) ? { section } : {},
    });
    if (isNavigationFailure(result, NavigationFailureType.duplicated)) settingsJump.value++;
  }

  /** 启动器窗口、脚本快捷键、托盘菜单共用一个入口。指令来自别的窗口，先核对再执行。 */
  async function dispatch(command: LauncherCommand): Promise<void> {
    try {
      switch (command.kind) {
        case "tool": {
          if (!tools.some((tool) => tool.id === command.toolId)) return;
          await revealMainWindow();
          await session.open(command.toolId);
          await router.push(toolEntryPath(command.toolId));
          return;
        }
        case "runScript":
          await runScript(command.scriptId);
          return;
        case "openScript":
          await focusScript(command.scriptId);
          return;
        case "openTask": {
          const row = activity.running.find(
            (item) => item.toolId === command.toolId && item.task.id === command.taskId,
          );
          if (row) await activity.open(row);
          return;
        }
        case "command":
          await runCommand(command.toolId, command.commandId);
          return;
        case "settings":
          await openSettings(command.section);
          return;
      }
    } catch (err) {
      // 兜住的是叫不回主窗口这类故障，那时窗口多半还收着：常驻到人看见
      useMessageStore().report(err, { duration: 0 });
    }
  }

  // 与启动器窗口的往来：它每次挂载都要一次条目，之后条目一变就整份重发
  let unlisten: UnlistenFn[] = [];
  let wired = false;

  async function pushItems(): Promise<void> {
    if (await getLauncher()) {
      // 每种露几条也一起发过去：小窗不自己去读本机存储，主窗口改了设置就重发
      await emitTo(LAUNCHER_LABEL, "launcher-items", {
        items: items.value,
        groupLimit: parseGroupLimit(groupLimitPref.value),
      });
    }
  }

  /** 条目发不出去只提示：下一次条目变化会再发一遍 */
  function syncItems(): void {
    void pushItems().catch((err: unknown) => useMessageStore().report(err));
  }

  function setGroupLimit(value: string): void {
    groupLimitPref.value = value;
    syncItems();
  }

  // 小窗没建出来时 pushItems 自己会跳过。建在 setup 里而不是 init 里：
  // init 是 AppShell 挂载后才调的，那时已经不在 store 的作用域里，store 销毁时停不掉
  watch(items, syncItems);

  /** 呼出或收起。收起后再呼出，输入框是空的。 */
  async function toggle(): Promise<void> {
    if (await toggleLauncher()) await pushItems();
  }

  /** 启动时接好往来，并把小窗先建出来加载好：第一次呼出不用等 */
  async function init(): Promise<void> {
    if (wired) return;
    const stops: UnlistenFn[] = [];
    try {
      stops.push(await onInterWindowEvent("launcher-ready", syncItems));
      stops.push(
        await onInterWindowEvent("launcher-command", ({ payload }) => {
          if (payload.requestId) {
            void emitTo(LAUNCHER_LABEL, "launcher-accepted", payload.requestId).catch(
              (err: unknown) => useMessageStore().report(err),
            );
          }
          void dispatch(payload);
        }),
      );
    } catch (err) {
      for (const stop of stops) stop();
      throw err;
    }
    unlisten = stops;
    wired = true;
    await ensureLauncher();
  }

  function dispose() {
    for (const stop of unlisten) stop();
    unlisten = [];
    wired = false;
  }

  return {
    items,
    dispatch,
    runScript,
    focusScript,
    openSettings,
    settingsJump,
    toggle,
    init,
    dispose,
    groupLimit: computed(() => groupLimitPref.value),
    setGroupLimit,
  };
});
