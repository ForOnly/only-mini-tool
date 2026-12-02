import { createMemoryHistory, createRouter, type RouteRecordRaw } from "vue-router";

import SettingsView from "@/settings/SettingsView.vue";
import ToolConfigView from "@/shell/ToolConfigView.vue";
import ToolLauncher from "@/shell/ToolLauncher.vue";
import ToolStageView from "@/shell/ToolStageView.vue";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { tools } from "@/tools/registry";

declare module "vue-router" {
  interface RouteMeta {
    /** 该路由所属的工具 id；仅工具内页面有 */
    tool?: string;
    /** 工具配置页对应的工具 id。不复用 tool：那会被全局守卫当成「进入工具」去开会话 */
    configTool?: string;
  }
}

// 工具路由不命名：页面一律按路径或页面名导航，父记录留名字会与空路径的布局子路由冲突
function toolRoutes(tool: (typeof tools)[number]): RouteRecordRaw {
  return {
    path: `/tool/${tool.id}`,
    component: ToolStageView,
    meta: { tool: tool.id },
    children: tool.routes,
  };
}

// 每个工具一条独立的配置路由，配置段挂成空路径子路由——
// /tool-config/<id> 必须同时匹配到本记录和子记录，嵌套视图才有内容可画
function toolConfigRoutes(): RouteRecordRaw[] {
  return tools.flatMap((tool) =>
    tool.settingsSection
      ? [
          {
            path: `/tool-config/${tool.id}`,
            component: ToolConfigView,
            meta: { configTool: tool.id },
            children: [{ path: "", component: tool.settingsSection }],
          },
        ]
      : [],
  );
}

export function buildRoutes(): RouteRecordRaw[] {
  return [
    { path: "/", name: "home", component: ToolLauncher },
    { path: "/settings", name: "settings", component: SettingsView },
    ...toolConfigRoutes(),
    ...tools.map(toolRoutes),
    // 未登记的地址一律回桌面
    { path: "/:pathMatch(.*)*", redirect: "/" },
  ];
}

export const router = createRouter({
  history: createMemoryHistory(),
  routes: buildRoutes(),
});

/** 各工具最后停留的页面：保活期间再次打开回到原处，关闭重开则从根页面进。 */
const lastToolPaths = new Map<string, string>();

export function toolEntryPath(toolId: string): string {
  if (!useToolSessionStore().isRunning(toolId)) {
    return `/tool/${toolId}`;
  }
  return lastToolPaths.get(toolId) ?? `/tool/${toolId}`;
}

router.beforeEach(async (to, from) => {
  // 离开工具去桌面：按工具声明决定保活还是销毁；去设置页不打扰
  const fromTool = from.meta.tool;
  if (fromTool && to.meta.tool !== fromTool && to.name !== "settings") {
    await useToolSessionStore().deactivate();
  }
  // 进入工具前先开会话（等待进行中的销毁结束）
  const toTool = to.meta.tool;
  if (toTool && !useToolSessionStore().isRunning(toTool)) {
    await useToolSessionStore().open(toTool);
  }
});

router.afterEach((to, _from, failure) => {
  // 只在导航成功后记录：被未保存确认拦下时仍停留在原页面
  if (!failure && to.meta.tool) {
    lastToolPaths.set(to.meta.tool, to.fullPath);
  }
});
