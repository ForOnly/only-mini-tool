/** 子窗口分发：?win=<kind>&<params> → 裸根组件（不经 AppShell）。 */

import { defineAsyncComponent, markRaw } from "vue";
import type { Component } from "vue";

export interface ChildWindowSpec {
  title: string;
  component: Component;
  props: Record<string, unknown>;
}

export function resolveChildWindow(query: URLSearchParams): ChildWindowSpec | null {
  const kind = query.get("win");
  if (!kind) return null;
  if (kind === "terminal") {
    const sessionIds = query.getAll("sessionIds");
    const titles = query.getAll("titles");
    return {
      title: "Terminal",
      component: markRaw(defineAsyncComponent(() => import("./TerminalWindowApp.vue"))),
      props: { sessionIds, titles },
    };
  }
  if (kind === "editor") {
    const scriptId = Number(query.get("scriptId") ?? "");
    if (!Number.isFinite(scriptId) || scriptId <= 0) {
      console.warn("[childWindow] editor window missing scriptId");
      return null;
    }
    return {
      title: "Editor",
      component: markRaw(defineAsyncComponent(() => import("./EditorWindowApp.vue"))),
      props: { scriptId },
    };
  }
  console.warn("[childWindow] unknown window kind:", kind);
  return null;
}
