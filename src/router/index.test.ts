import { isNavigationFailure, NavigationFailureType } from "vue-router";
import { beforeEach, describe, expect, it, vi } from "vitest";

// 工具注册表与会话的替身：守卫只关心 id、是否保活、是否在运行
const fake = vi.hoisted(() => {
  const page = { name: "Page", render: () => null };
  const section = () => Promise.resolve({ default: { name: "Section" } });
  const tools = [
    {
      id: "alpha",
      labelKey: "tools.alpha",
      icon: {},
      order: 20,
      routes: [{ path: "", name: "page:alpha", component: page }],
      persistOnDeactivate: false,
      settingsSection: section,
    },
    {
      id: "beta",
      labelKey: "tools.beta",
      icon: {},
      order: 10,
      routes: [
        {
          path: "",
          component: page,
          children: [
            { path: "", name: "page:beta.list", component: page },
            { path: ":id(\\d+)", name: "page:beta.editor", component: page },
          ],
        },
      ],
    },
  ];
  const running = new Set<string>();
  let active: string | null = null;
  return {
    tools,
    running,
    open: vi.fn(async (id: string) => {
      running.add(id);
      active = id;
    }),
    deactivate: vi.fn(async () => {
      if (active && tools.find((t) => t.id === active)?.persistOnDeactivate === false) {
        running.delete(active);
      }
    }),
    isRunning: (id: string) => running.has(id),
  };
});

vi.mock("@/platform/toolSession", () => ({ useToolSession: () => fake }));
vi.mock("@/tools/registry", () => ({ tools: fake.tools }));

const { buildRoutes, router, toolEntryPath } = await import("@/router");

describe("buildRoutes", () => {
  const routes = buildRoutes();
  const names = routes.map((r) => r.name);

  it("每个工具一条 /tool/<id>，子路由来自工具声明，meta 标明所属工具", () => {
    expect(names.slice(0, 3)).toEqual(["home", "settings", "tool-config"]);
    const beta = routes.find((r) => r.path === "/tool/beta");
    expect(beta?.name).toBeUndefined();
    expect(beta?.meta).toEqual({ tool: "beta" });
    expect(beta?.children).toHaveLength(1);
  });

  it("只有声明了配置段的工具才有 /tool-config 子路由", () => {
    const config = routes.find((r) => r.name === "tool-config");
    expect(config?.path).toBe("/tool-config/:toolId");
    expect((config?.children ?? []).map((c) => c.path)).toEqual(["alpha"]);
  });

  it("未登记地址的兜底路由排在最后", () => {
    const last = routes.at(-1);
    expect(last?.path).toBe("/:pathMatch(.*)*");
    expect(last?.redirect).toBe("/");
  });
});

describe("导航守卫", () => {
  beforeEach(async () => {
    // 先归位再清记录：归位本身可能正当触发 deactivate
    await router.replace("/");
    fake.running.clear();
    fake.open.mockClear();
    fake.deactivate.mockClear();
  });

  it("进入未运行的工具先开会话", async () => {
    await router.push("/tool/beta");
    expect(fake.open).toHaveBeenCalledTimes(1);
    expect(fake.open).toHaveBeenCalledWith("beta");
    expect(router.currentRoute.value.path).toBe("/tool/beta");
  });

  it("工具内切换页面不重复开会话", async () => {
    await router.push("/tool/beta");
    await router.push("/tool/beta/7");
    expect(fake.open).toHaveBeenCalledTimes(1);
  });

  it("回桌面触发 deactivate，去设置不触发", async () => {
    await router.push("/tool/beta");
    await router.push("/settings");
    expect(fake.deactivate).not.toHaveBeenCalled();
    await router.push("/tool/beta");
    expect(fake.deactivate).not.toHaveBeenCalled();
    await router.push("/");
    expect(fake.deactivate).toHaveBeenCalledTimes(1);
  });

  it("声明不保活的工具回桌面即关闭，再进从根页面开", async () => {
    await router.push("/tool/alpha");
    await router.push("/");
    expect(fake.isRunning("alpha")).toBe(false);
    expect(toolEntryPath("alpha")).toBe("/tool/alpha");
  });

  it("保活的工具记住最后停留的页面", async () => {
    await router.push("/tool/beta");
    await router.push("/tool/beta/7");
    await router.push("/");
    expect(fake.isRunning("beta")).toBe(true);
    expect(toolEntryPath("beta")).toBe("/tool/beta/7");
  });

  it("未登记地址重定向回桌面", async () => {
    await router.push("/nowhere");
    expect(router.currentRoute.value.name).toBe("home");
  });

  it("被拦下的导航不记录停留页面", async () => {
    await router.push("/tool/beta/7");
    const remove = router.beforeEach((to) => to.path !== "/tool/beta/9");
    try {
      const failure = await router.push("/tool/beta/9");
      expect(isNavigationFailure(failure, NavigationFailureType.aborted)).toBe(true);
      expect(toolEntryPath("beta")).toBe("/tool/beta/7");
    } finally {
      remove();
    }
  });
});
