import { createRouter, createMemoryHistory } from "vue-router";
import { createPinia, disposePinia, setActivePinia, type Pinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// 小窗与窗口间事件的替身：只记下发了什么、接了什么
const quick = vi.hoisted(() => ({
  LAUNCHER_LABEL: "quick-launcher",
  getLauncher: vi.fn(),
  ensureLauncher: vi.fn(),
  toggleLauncher: vi.fn(),
}));
vi.mock("@/platform/quickLauncher", () => quick);

const event = vi.hoisted(() => ({ emitTo: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ emitTo: event.emitTo }));

type Handler = (event: { payload: unknown }) => void;
const interWindow = vi.hoisted(() => {
  const handlers = new Map<string, Handler>();
  return {
    handlers,
    onInterWindowEvent: vi.fn(),
  };
});
vi.mock("@/platform/events", () => ({ onInterWindowEvent: interWindow.onInterWindowEvent }));

const mainWindow = vi.hoisted(() => ({ revealMainWindow: vi.fn() }));
vi.mock("@/platform/mainWindow", () => mainWindow);

const routing = vi.hoisted(() => ({
  router: { push: vi.fn() },
  toolEntryPath: (id: string) => ({ name: `page:${id}` }),
}));
vi.mock("@/router", () => routing);

// 两个工具：ocr 贡献一条后台命令、一条前台命令；scripts 不贡献命令
const registry = vi.hoisted(() => {
  const commands = {
    screenshot: { id: "screenshot", labelKey: "ocr.screenshot", background: true, run: vi.fn() },
    history: { id: "history", labelKey: "ocr.history", run: vi.fn() },
  };
  return {
    commands,
    tools: [
      { id: "ocr", labelKey: "tools.ocr", commands: [commands.screenshot, commands.history] },
      { id: "scripts", labelKey: "tools.scripts", commands: [] },
    ],
  };
});
vi.mock("@/tools/registry", () => ({ tools: registry.tools }));

// 文案直接返回键名，断言里好认
vi.mock("@/i18n", () => ({ i18n: { global: { t: (key: string) => key } } }));

const stores = await vi.hoisted(async () => {
  const { reactive } = await import("vue");
  return {
    // 得是响应式的：条目从进行中的任务里算出来
    activity: {
      running: reactive<Array<{ toolId: string; task: { id: string; title: string } }>>([]),
      open: vi.fn(),
    },
    directory: { list: [] as Array<{ id: number }> },
    session: { ensure: vi.fn(), open: vi.fn() },
    scripts: {
      openEditor: vi.fn(),
      startInBackground: vi.fn(),
      requestRun: vi.fn(),
      requestFocus: vi.fn(),
    },
    notification: { push: vi.fn() },
    updater: { check: vi.fn() },
    message: { report: vi.fn(), warning: vi.fn() },
  };
});
vi.mock("@/platform/activityStore", () => ({ useActivityStore: () => stores.activity }));
vi.mock("@/platform/scriptDirectoryStore", () => ({
  useScriptDirectoryStore: () => stores.directory,
}));
vi.mock("@/platform/toolSessionStore", () => ({ useToolSessionStore: () => stores.session }));
vi.mock("@/tools/scripts/scriptsStore", () => ({ useScriptsStore: () => stores.scripts }));
vi.mock("@/platform/notificationStore", () => ({
  useNotificationStore: () => stores.notification,
}));
vi.mock("@/composables/updaterStore", () => ({ useUpdaterStore: () => stores.updater }));
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => stores.message }));

const { useLauncherStore } = await import("./launcherStore");

/** 界面偏好记在 localStorage；node 环境里换成一张表 */
function stubStorage(): Map<string, string> {
  const storage = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => void storage.set(key, value),
  });
  return storage;
}

describe("launcherStore", () => {
  let pinia: Pinia;

  beforeEach(() => {
    pinia = createPinia();
    setActivePinia(pinia);
    stores.activity.running.splice(0);
    stores.directory.list = [];
    interWindow.handlers.clear();
    for (const mock of [
      quick.getLauncher,
      quick.ensureLauncher,
      quick.toggleLauncher,
      event.emitTo,
      interWindow.onInterWindowEvent,
      mainWindow.revealMainWindow,
      routing.router.push,
      stores.activity.open,
      stores.session.ensure,
      stores.session.open,
      stores.scripts.startInBackground,
      stores.scripts.openEditor,
      stores.scripts.requestRun,
      stores.scripts.requestFocus,
      stores.notification.push,
      stores.updater.check,
      stores.message.report,
      stores.message.warning,
      registry.commands.screenshot.run,
      registry.commands.history.run,
    ]) {
      mock.mockReset();
    }
    interWindow.onInterWindowEvent.mockImplementation(async (name: string, handler: Handler) => {
      interWindow.handlers.set(name, handler);
      return () => {
        interWindow.handlers.delete(name);
      };
    });
    quick.getLauncher.mockResolvedValue({ label: "quick-launcher" });
    quick.ensureLauncher.mockResolvedValue(undefined);
    quick.toggleLauncher.mockResolvedValue(true);
    mainWindow.revealMainWindow.mockResolvedValue(undefined);
    stores.activity.open.mockResolvedValue(undefined);
    stores.session.ensure.mockResolvedValue(undefined);
    stores.session.open.mockResolvedValue(undefined);
    stores.scripts.startInBackground.mockResolvedValue(true);
    stores.scripts.requestRun.mockResolvedValue(7);
    stores.scripts.requestFocus.mockResolvedValue(7);
    stores.notification.push.mockResolvedValue(true);
    registry.commands.screenshot.run.mockResolvedValue(undefined);
    registry.commands.history.run.mockResolvedValue({ name: "page:ocr" });
  });

  afterEach(() => {
    // 上一轮的 store 还看着进行中的任务：dispose 掉，免得它替下一轮用例推条目
    disposePinia(pinia);
  });

  it("条目里不列启动器自己，检查更新还在", () => {
    const items = useLauncherStore().items;
    expect(items.some((item) => item.id === "command:shell:launcher")).toBe(false);
    expect(items.map((item) => item.id)).toContain("command:shell:check-update");
  });

  it("设置分区带上「设置」作匹配词：分区名里没有这两个字，不带就搜不到；别的条目不带上它", async () => {
    const { searchMatcher } = await import("@/utils/search");
    const items = useLauncherStore().items;
    const settings = items.filter((item) => item.group === "settings");
    expect(settings).toHaveLength(6);
    expect(
      settings
        .filter(searchMatcher("settings.title settings.keywords.about"))
        .map((item) => item.id),
    ).toEqual(["settings:about"]);
    expect(items.filter(searchMatcher("settings.title"))).toEqual(settings);
  });

  it("设置里改了每种显示几条：记进本机存储，并把新值随条目发给小窗", async () => {
    const storage = stubStorage();
    try {
      const launcher = useLauncherStore();
      expect(launcher.groupLimit).toBe("5");

      launcher.setGroupLimit("8");
      await vi.waitFor(() => {
        expect(storage.get("launcher.groupLimit")).toBe("8");
        expect(event.emitTo).toHaveBeenCalledWith("quick-launcher", "launcher-items", {
          items: launcher.items,
          groupLimit: 8,
        });
      });
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("本机存储里的值坏了：按默认值发", async () => {
    stubStorage().set("launcher.groupLimit", "abc");
    try {
      const launcher = useLauncherStore();
      await launcher.init();
      interWindow.handlers.get("launcher-ready")?.({ payload: null });
      await vi.waitFor(() =>
        expect(event.emitTo).toHaveBeenCalledWith("quick-launcher", "launcher-items", {
          items: launcher.items,
          groupLimit: 5,
        }),
      );
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("快捷键呼出：开了就推一次条目，收起不推", async () => {
    const launcher = useLauncherStore();
    await launcher.dispatch({ kind: "command", toolId: null, commandId: "launcher" });
    expect(quick.toggleLauncher).toHaveBeenCalledTimes(1);
    expect(event.emitTo).toHaveBeenCalledWith("quick-launcher", "launcher-items", {
      items: launcher.items,
      groupLimit: 5,
    });

    quick.toggleLauncher.mockResolvedValue(false);
    await launcher.dispatch({ kind: "command", toolId: null, commandId: "launcher" });
    expect(event.emitTo).toHaveBeenCalledTimes(1);
  });

  it("呼出启动器只认壳自己的命令：带 toolId 的同名命令不当成呼出", async () => {
    await useLauncherStore().dispatch({ kind: "command", toolId: "ocr", commandId: "launcher" });
    expect(quick.toggleLauncher).not.toHaveBeenCalled();
    expect(mainWindow.revealMainWindow).not.toHaveBeenCalled();
  });

  it("不认识的命令直接忽略，不把主窗口叫出来", async () => {
    const launcher = useLauncherStore();
    await launcher.dispatch({ kind: "command", toolId: "ocr", commandId: "nope" });
    await launcher.dispatch({ kind: "command", toolId: "ghost", commandId: "screenshot" });
    await launcher.dispatch({ kind: "command", toolId: null, commandId: "nope" });
    expect(mainWindow.revealMainWindow).not.toHaveBeenCalled();
    expect(stores.session.open).not.toHaveBeenCalled();
    expect(stores.message.report).not.toHaveBeenCalled();
  });

  it("检查更新：进设置的关于分区并开始检查", async () => {
    await useLauncherStore().dispatch({ kind: "command", toolId: null, commandId: "check-update" });
    expect(mainWindow.revealMainWindow).toHaveBeenCalledTimes(1);
    expect(routing.router.push).toHaveBeenCalledWith({
      name: "settings",
      query: { section: "about" },
    });
    expect(stores.updater.check).toHaveBeenCalledTimes(1);
  });

  it("前台命令：显示主窗口、打开工具会话、执行并按返回值导航", async () => {
    await useLauncherStore().dispatch({ kind: "command", toolId: "ocr", commandId: "history" });
    expect(mainWindow.revealMainWindow).toHaveBeenCalledTimes(1);
    expect(stores.session.open).toHaveBeenCalledWith("ocr");
    expect(registry.commands.history.run).toHaveBeenCalledTimes(1);
    expect(routing.router.push).toHaveBeenCalledWith({ name: "page:ocr" });
  });

  it("后台命令不拉主窗口；失败时补一条系统通知，通知发出去了提示就不常驻", async () => {
    const failure = new Error("boom");
    registry.commands.screenshot.run.mockRejectedValue(failure);
    const launcher = useLauncherStore();

    await launcher.dispatch({ kind: "command", toolId: "ocr", commandId: "screenshot" });
    expect(mainWindow.revealMainWindow).not.toHaveBeenCalled();
    expect(stores.session.ensure).toHaveBeenCalledWith("ocr");
    expect(stores.notification.push).toHaveBeenCalledTimes(1);
    expect(stores.message.report).toHaveBeenLastCalledWith(failure);
  });

  it("后台命令失败而通知没发出去：提示常驻", async () => {
    const failure = new Error("boom");
    registry.commands.screenshot.run.mockRejectedValue(failure);
    stores.notification.push.mockResolvedValue(false);
    await useLauncherStore().dispatch({ kind: "command", toolId: "ocr", commandId: "screenshot" });
    expect(stores.message.report).toHaveBeenLastCalledWith(failure, { duration: 0 });
  });

  it("通知这一步自己出错，也按没发出去处理，原始原因不丢", async () => {
    const failure = new Error("boom");
    registry.commands.screenshot.run.mockRejectedValue(failure);
    stores.notification.push.mockRejectedValue(new Error("notify failed"));
    await useLauncherStore().dispatch({ kind: "command", toolId: "ocr", commandId: "screenshot" });
    expect(stores.message.report).toHaveBeenLastCalledWith(failure, { duration: 0 });
  });

  it("执行出错时提示常驻：那时窗口多半收在托盘里", async () => {
    const failure = new Error("cannot reveal");
    mainWindow.revealMainWindow.mockRejectedValue(failure);
    await useLauncherStore().dispatch({ kind: "settings", section: null });
    expect(stores.message.report).toHaveBeenCalledWith(failure, { duration: 0 });
  });

  it("定位脚本时按编辑页实际停着的脚本导航：被别的稿拦下就去那一稿", async () => {
    stores.directory.list = [{ id: 7 }, { id: 8 }];
    stores.scripts.openEditor.mockResolvedValue(8);
    await useLauncherStore().focusScript(7);
    expect(stores.scripts.openEditor).toHaveBeenCalledWith(7);
    expect(routing.router.push).toHaveBeenLastCalledWith({
      name: "page:scripts.editor",
      params: { scriptId: 8 },
    });
  });

  it("启动器打开脚本只定位，不执行", async () => {
    stores.directory.list = [{ id: 7 }];
    stores.scripts.openEditor.mockResolvedValue(7);
    const launcher = useLauncherStore();
    const item = launcher.items.find((item) => item.group === "script")!;
    expect(item.command).toEqual({ kind: "openScript", scriptId: 7 });
    expect(item.alt).toEqual({ kind: "runScript", scriptId: 7 });
    await launcher.dispatch(item.command);
    expect(stores.scripts.openEditor).toHaveBeenCalledWith(7);
    expect(stores.scripts.requestRun).not.toHaveBeenCalled();
    expect(stores.scripts.startInBackground).not.toHaveBeenCalled();
  });

  it("不认识的脚本 id 直接忽略", async () => {
    await useLauncherStore().focusScript(7);
    await useLauncherStore().runScript(7);
    expect(mainWindow.revealMainWindow).not.toHaveBeenCalled();
    expect(stores.scripts.requestRun).not.toHaveBeenCalled();
    expect(stores.scripts.startInBackground).not.toHaveBeenCalled();
  });

  it("后台没开跑（已在跑或参数没过）时去它的运行模式，不重跑", async () => {
    stores.directory.list = [{ id: 7 }];
    stores.scripts.startInBackground.mockResolvedValue(false);
    await useLauncherStore().runScript(7);
    expect(stores.session.ensure).toHaveBeenCalledWith("scripts");
    expect(stores.scripts.requestFocus).toHaveBeenCalledWith(7);
    expect(stores.scripts.requestRun).not.toHaveBeenCalled();
  });

  it("开跑后才失败：把人带到运行模式，再报原因", async () => {
    stores.directory.list = [{ id: 7 }];
    const failure = new Error("runtime missing");
    stores.scripts.startInBackground.mockImplementation(
      async (_id: number, onFailure: (err: unknown) => void) => {
        onFailure(failure);
        return true;
      },
    );
    await useLauncherStore().runScript(7);
    await vi.waitFor(() => expect(stores.message.report).toHaveBeenLastCalledWith(failure));
    expect(stores.scripts.requestFocus).toHaveBeenCalledWith(7);
  });

  it("接收命令后回执，重复打开同一设置分区也触发定位", async () => {
    event.emitTo.mockResolvedValue(undefined);
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ name: "settings", path: "/settings", component: { render: () => null } }],
    });
    await router.push("/settings?section=about");
    routing.router.push.mockResolvedValueOnce(await router.push("/settings?section=about"));
    const launcher = useLauncherStore();
    await launcher.init();
    interWindow.handlers.get("launcher-command")?.({
      payload: { kind: "settings", section: "about", requestId: "req" },
    });
    expect(event.emitTo).toHaveBeenCalledWith("quick-launcher", "launcher-accepted", "req");
    await vi.waitFor(() => expect(launcher.settingsJump).toBe(1));
  });

  it("启动时接好往来并预建小窗；重复 init 不再接线", async () => {
    const launcher = useLauncherStore();
    await launcher.init();
    await launcher.init();
    expect(interWindow.onInterWindowEvent).toHaveBeenCalledTimes(2);
    expect(quick.ensureLauncher).toHaveBeenCalledTimes(1);

    interWindow.handlers.get("launcher-command")?.({
      payload: { kind: "command", toolId: null, commandId: "launcher" },
    });
    expect(quick.toggleLauncher).toHaveBeenCalledTimes(1);
    // 呼出时推一次条目
    await vi.waitFor(() => expect(event.emitTo).toHaveBeenCalledTimes(1));

    // 小窗挂载好来要条目：再推一次
    interWindow.handlers.get("launcher-ready")?.({ payload: null });
    await vi.waitFor(() => expect(event.emitTo).toHaveBeenCalledTimes(2));
  });

  it("dispose 后可以重新接线，条目变化只推一次", async () => {
    const launcher = useLauncherStore();
    await launcher.init();
    launcher.dispose();
    expect(interWindow.handlers.size).toBe(0);
    await launcher.init();
    expect(interWindow.handlers.size).toBe(2);

    stores.activity.running.push({ toolId: "ocr", task: { id: "t1", title: "task" } });
    await vi.waitFor(() => expect(event.emitTo).toHaveBeenCalledTimes(1));
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(event.emitTo).toHaveBeenCalledTimes(1);
    expect(event.emitTo.mock.calls[0][2].items[0]).toMatchObject({
      id: "running:ocr:t1",
      group: "running",
    });
  });

  it("store 销毁后不再推条目", async () => {
    const own = createPinia();
    setActivePinia(own);
    await useLauncherStore().init();
    disposePinia(own);

    stores.activity.running.push({ toolId: "ocr", task: { id: "t1", title: "task" } });
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(event.emitTo).not.toHaveBeenCalled();
  });

  it("接线中途失败：撤掉已接的监听并抛出，不建小窗", async () => {
    const stop = vi.fn();
    interWindow.onInterWindowEvent.mockImplementationOnce(async () => stop);
    interWindow.onInterWindowEvent.mockRejectedValueOnce(new Error("listen failed"));

    await expect(useLauncherStore().init()).rejects.toThrow("listen failed");
    expect(stop).toHaveBeenCalledTimes(1);
    expect(quick.ensureLauncher).not.toHaveBeenCalled();
  });
});
