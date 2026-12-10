import type { Component } from "vue";
import type { StoreDefinition } from "pinia";
import type { RouteRecordRaw } from "vue-router";

/** 工具会话控制器：关闭时由 toolSession 经 registry 调度，只做资源释放。 */
export interface ToolSessionController {
  dispose: () => Promise<void>;
  /** 关闭会丢的东西（如未保存的草稿）：启动器的关闭确认逐条显示，不提供则用通用提示 */
  closeWarnings?: () => string[];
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
}
