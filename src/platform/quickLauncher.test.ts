import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** 窗口替身：按 label 找得到，可见状态跟着 show / hide 走 */
const fake = vi.hoisted(() => {
  class FakeWindow {
    static instances: FakeWindow[] = [];
    isVisible = vi.fn(async () => state.visible);
    hide = vi.fn(async () => {
      state.visible = false;
    });
    show = vi.fn(async () => {
      state.visible = true;
    });
    setFocus = vi.fn(async () => undefined);
    setPosition = vi.fn(async () => undefined);
    once = vi.fn();

    constructor(
      public label: string,
      public options: Record<string, unknown>,
    ) {
      FakeWindow.instances.push(this);
    }

    static getByLabel(label: string): Promise<FakeWindow | null> {
      return Promise.resolve(FakeWindow.instances.find((item) => item.label === label) ?? null);
    }
  }
  const state = { visible: false };
  return {
    state,
    FakeWindow,
    cursorPosition: vi.fn(),
    monitorFromPoint: vi.fn(),
    primaryMonitor: vi.fn(),
  };
});

vi.mock("@tauri-apps/api/webviewWindow", () => ({ WebviewWindow: fake.FakeWindow }));
vi.mock("@tauri-apps/api/window", () => ({
  cursorPosition: fake.cursorPosition,
  monitorFromPoint: fake.monitorFromPoint,
  primaryMonitor: fake.primaryMonitor,
  PhysicalPosition: class {
    constructor(
      public x: number,
      public y: number,
    ) {}
  },
}));

const message = vi.hoisted(() => ({ error: vi.fn() }));
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => message }));
vi.mock("@/i18n", () => ({ i18n: { global: { t: (key: string) => key } } }));

const { ensureLauncher, getLauncher, toggleLauncher } = await import("./quickLauncher");

/** 1920×1080、缩放 1.5 的副屏，在主屏左边 */
const monitor = {
  position: { x: -1920, y: 0 },
  size: { width: 1920, height: 1080 },
  workArea: { position: { x: -1920, y: 0 }, size: { width: 1920, height: 1080 } },
  scaleFactor: 1.5,
};

describe("quickLauncher", () => {
  beforeEach(() => {
    fake.FakeWindow.instances.length = 0;
    fake.state.visible = false;
    for (const mock of [
      fake.cursorPosition,
      fake.monitorFromPoint,
      fake.primaryMonitor,
      message.error,
    ]) {
      mock.mockReset();
    }
    fake.cursorPosition.mockResolvedValue({ x: -960, y: 400 });
    fake.monitorFromPoint.mockResolvedValue(monitor);
    // 建窗要用当前地址拼小窗的地址
    vi.stubGlobal("window", { location: { href: "http://localhost/" } });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("没建过时找不到小窗", async () => {
    await expect(getLauncher()).resolves.toBeNull();
  });

  it("呼出：挪到鼠标所在屏幕的水平居中偏上处，再显示、聚焦", async () => {
    await expect(toggleLauncher()).resolves.toBe(true);
    const launcher = fake.FakeWindow.instances[0];
    expect(launcher.options).toMatchObject({
      url: "http://localhost/?win=launcher",
      visible: false,
      alwaysOnTop: true,
      skipTaskbar: true,
    });
    // 逻辑宽 720，在 1.5 倍缩放的屏上是 1080 个物理像素
    expect(launcher.setPosition).toHaveBeenCalledTimes(1);
    expect(launcher.setPosition).toHaveBeenCalledWith({ x: -1500, y: 173 });
    expect(launcher.show).toHaveBeenCalledTimes(1);
    expect(launcher.setFocus).toHaveBeenCalledTimes(1);
  });

  it("高缩放窄屏在可用工作区居中并避开任务栏", async () => {
    fake.monitorFromPoint.mockResolvedValue({
      ...monitor,
      scaleFactor: 2,
      workArea: { position: { x: 60, y: 40 }, size: { width: 1080, height: 1000 } },
    });
    await toggleLauncher();
    expect(fake.FakeWindow.instances[0].setPosition).toHaveBeenCalledWith({ x: 84, y: 200 });
  });

  it("鼠标不在任何屏幕上时退回主显示器", async () => {
    fake.monitorFromPoint.mockResolvedValue(null);
    fake.primaryMonitor.mockResolvedValue(monitor);
    await expect(toggleLauncher()).resolves.toBe(true);
    expect(fake.primaryMonitor).toHaveBeenCalledTimes(1);
    expect(fake.FakeWindow.instances[0].setPosition).toHaveBeenCalledTimes(1);
  });

  it("已开着时收起，返回 false", async () => {
    await expect(toggleLauncher()).resolves.toBe(true);
    await expect(toggleLauncher()).resolves.toBe(false);
    const launcher = fake.FakeWindow.instances[0];
    expect(launcher.show).toHaveBeenCalledTimes(1);
    expect(launcher.hide).toHaveBeenCalledTimes(1);
  });

  it("快速连按两次：后一次等前一次做完，只建一个窗口，结果是收起", async () => {
    const first = toggleLauncher();
    const second = toggleLauncher();
    await expect(first).resolves.toBe(true);
    await expect(second).resolves.toBe(false);
    expect(fake.FakeWindow.instances).toHaveLength(1);
  });

  it("预建还没完成时呼出，不再建第二个", async () => {
    const prepared = ensureLauncher();
    const toggled = toggleLauncher();
    await prepared;
    await expect(toggled).resolves.toBe(true);
    expect(fake.FakeWindow.instances).toHaveLength(1);
    expect(fake.FakeWindow.instances[0].show).toHaveBeenCalledTimes(1);
  });

  it("上一次呼出失败不卡住后面的", async () => {
    fake.cursorPosition.mockRejectedValueOnce(new Error("cursor unavailable"));
    await expect(toggleLauncher()).rejects.toThrow("cursor unavailable");
    await expect(toggleLauncher()).resolves.toBe(true);
    expect(fake.FakeWindow.instances).toHaveLength(1);
  });
});
