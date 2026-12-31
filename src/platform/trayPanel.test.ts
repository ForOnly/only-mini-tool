import { beforeEach, describe, it, expect, vi } from "vitest";
import type { Monitor } from "@tauri-apps/api/window";
import { createPanel, panelBounds } from "./trayPanel";

const fake = vi.hoisted(() => ({
  callbacks: new Map<string, (event: { payload: unknown }) => void | Promise<void>>(),
  focus: vi.fn(),
  monitor: vi.fn(),
  session: "",
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, callback: (event: { payload: unknown }) => void | Promise<void>) => {
    fake.callbacks.set(name, callback);
    return () => fake.callbacks.delete(name);
  },
  emitTo: async (_label: string, name: string, data: { session: string }) => {
    if (name !== "tray-content") return;
    fake.session = data.session;
    fake.callbacks.get("tray-measured")?.({ payload: { session: data.session, height: 400 } });
  },
}));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  WebviewWindow: class {
    static async getByLabel() {
      return null;
    }
    constructor() {
      fake.callbacks.get("tray-mounted")?.({ payload: null });
    }
    async setSize() {}
    async setPosition() {}
    async show() {}
    async hide() {}
    async destroy() {}
    setFocus = fake.focus;
  },
}));
vi.mock("@tauri-apps/api/window", () => ({
  monitorFromPoint: fake.monitor,
  PhysicalPosition: class {},
  PhysicalSize: class {},
}));
const monitor = {
  workArea: { position: { x: -1920, y: 0 }, size: { width: 1920, height: 1000 } },
  scaleFactor: 1.5,
} as Monitor;
describe("托盘浮层", () => {
  beforeEach(() => {
    fake.callbacks.clear();
    fake.monitor.mockResolvedValue(monitor);
  });
  it("缩放副屏右下角不越界，超高菜单保留上下边距", () => {
    expect(panelBounds(monitor, { x: -4, y: 1050 }, 400)).toEqual({
      x: -486,
      y: 388,
      width: 474,
      height: 600,
    });
    expect(panelBounds(monitor, { x: -1920, y: 0 }, 1200)).toEqual({
      x: -1908,
      y: 12,
      width: 474,
      height: 976,
    });
  });
  it("固定脚本默认打开，只有显式点击运行才执行，过期或重复选择无效", async () => {
    vi.stubGlobal("window", { location: { href: "http://localhost/" } });
    const action = vi.fn();
    const panel = createPanel(action);
    const show = () =>
      panel.show({ x: -10, y: 1000 }, [{ kind: "item", id: "script:7", text: "测试" }]);
    try {
      await show();
      const select = fake.callbacks.get("tray-select")!;
      const session = fake.session;
      await select({ payload: { session, id: "script:7" } });
      await select({ payload: { session, id: "script:7", run: true } });
      await show();
      await select({ payload: { session, id: "script:7", run: true } });
      await select({ payload: { session: fake.session, id: "script:7", run: true } });
      await show();
      await select({ payload: { session: fake.session } });
      await select({ payload: { session: fake.session, id: "script:7", run: true } });
      expect(action.mock.calls).toEqual([["script:7"], ["run:script:7"]]);
    } finally {
      await panel.close();
      vi.unstubAllGlobals();
    }
    expect(fake.callbacks.size).toBe(0);
  });
});
