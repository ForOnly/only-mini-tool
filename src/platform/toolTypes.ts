import type { Component } from "vue";
import type { StoreDefinition } from "pinia";
import type { RouteLocationRaw, RouteRecordRaw } from "vue-router";

import type { ScriptRunStatus } from "@/api/types";

/** 工具会话控制器：关闭时由 toolSession 经 registry 调度，只做资源释放。 */
export interface ToolSessionController {
  dispose: () => Promise<void>;
  /** 关闭会丢的东西（如未保存的草稿）：启动器的关闭确认逐条显示，不提供则用通用提示 */
  closeWarnings?: () => string[];
  /** 退出应用时会丢的东西，可以比关闭工具时点名得更全（如进行中的识别） */
  exitWarnings?: () => string[];
}

export type NotificationCategory = "script" | "ocr" | "update";

interface ActivityTaskBase {
  /** 工具内唯一 */
  id: string;
  title: string;
  /** 工具自己认得的补充信息（如脚本那次运行的 run id），打开结果时原样带回 */
  detail?: string;
}

/** 进行中或刚结束的任务。标题栏徽标、活动面板、托盘状态与启动器顶部都读同一份。 */
export interface RunningTask extends ActivityTaskBase {
  status: "running";
  /** 开始时间（毫秒时间戳） */
  startedAt?: number;
}

export interface FinishedTask extends ActivityTaskBase {
  status: ScriptRunStatus;
  durationMs?: number;
  exitCode?: number | null;
  /** 结束时的一句话（如识别出多少字）；活动面板与通知有它就显示它，没有就用状态 */
  note?: string;
}

export type ActivityTask = RunningTask | FinishedTask;

/** 工具告诉壳「去这一页」。壳先显示主窗口、打开工具会话，再按它导航。 */
export type NavigationTarget = RouteLocationRaw;

export interface ToolActivity {
  /** 进行中的任务；每次读取都现算 */
  running: () => RunningTask[];
  /** 本次运行期间结束的任务，新的在前 */
  recent: () => FinishedTask[];
  /** 准备好打开它（进行中的聚焦，已结束的看结果），返回要去的页面 */
  open: (task: ActivityTask) => Promise<NavigationTarget> | NavigationTarget;
  cancel: (task: RunningTask) => Promise<void> | void;
  /** 结束时的系统通知文案；应用不在前台才发，取消的不发 */
  notify?: {
    category: NotificationCategory;
    text: (task: FinishedTask) => { title: string; body: string };
  };
}

/** 贡献到快速启动器的命令（托盘菜单里的识别动作也按 id 调到它们）。壳先显示主窗口、打开工具会话，再调 `run` 并按返回值导航。
 *  `background` 的命令反过来：人在别的窗口里发起的（截图识别这类），只把工具会话备好，不拉主窗口。 */
export interface ToolCommand {
  id: string;
  labelKey: string;
  /** 额外的匹配词（文案键）；名称本身总是参与匹配 */
  keywordsKey?: string;
  /** 不显示主窗口，也不按返回值导航 */
  background?: boolean;
  run: () => Promise<NavigationTarget | void> | NavigationTarget | void;
}

/** 编译期工具贡献点；系统 Settings 不进此 registry。 */
export interface ToolDefinition {
  id: string;
  labelKey: string;
  descriptionKey?: string;
  /** Launcher 卡片图标：各工具自带，根元素带 .icon */
  icon: Component;
  order: number;
  /** 工具内页面（挂在 /tool/<id> 下）；组件一律动态 import，不进启动包 */
  routes: RouteRecordRaw[];
  /** 回桌面是否保活；false 时 deactivate 等同 dispose。默认 true */
  persistOnDeactivate?: boolean;
  /** 工具自有配置段（动态 import）；无则 Launcher「配置」禁用 */
  settingsSection?: () => Promise<{ default: Component }>;
  /** 工具级状态；关闭工具时整体 $dispose，下次使用即全新实例 */
  stores?: StoreDefinition[];
  session?: ToolSessionController;
  /** 快速启动器里的命令；托盘菜单的识别动作也按 id 调它们 */
  commands?: ToolCommand[];
  /** 进行中的任务，驱动标题栏徽标、活动面板、托盘状态与启动器 */
  activity?: ToolActivity;
}
