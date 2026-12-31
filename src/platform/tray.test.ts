import { beforeEach, describe, expect, it, vi } from "vitest";

/** 托盘登记表替身，行为照 Tauri 来：登记跟着进程走，按登记名查到的是最早的那个，关掉才移除 */
const registry = vi.hoisted(() => {
  const menus: { popup: ReturnType<typeof vi.fn>; close: ReturnType<typeof vi.fn> }[] = [];
  const trays: { rid: number; id: string; closed: boolean }[] = [];
  let nextRid = 1;
  class TrayIcon {
    rid: number;
    id: string;

    constructor(rid: number, id: string) {
      this.rid = rid;
      this.id = id;
    }

    static async new(options: { id?: string; action?: (event: unknown) => void }) {
      const tray = new TrayIcon(nextRid++, options.id ?? "");
      trays.push({ rid: tray.rid, id: tray.id, closed: false });
      return tray;
    }

    static async getById(id: string) {
      const found = trays.find((tray) => tray.id === id && !tray.closed);
      return found ? new TrayIcon(found.rid, found.id) : null;
    }

    async close() {
      const entry = trays.find((tray) => tray.rid === this.rid);
      if (entry) entry.closed = true;
    }

    async setMenu() {}
    async setIcon() {}
    async setTooltip() {}
  }
  return { trays, TrayIcon, menus };
});

vi.mock("@tauri-apps/api/tray", () => ({ TrayIcon: registry.TrayIcon }));
vi.mock("@tauri-apps/api/menu", () => ({
  Menu: {
    new: async () => {
      const menu = { popup: vi.fn(async () => undefined), close: vi.fn(async () => undefined) };
      registry.menus.push(menu);
      return menu;
    },
  },
}));
vi.mock("@/assets/tray-icon.png?inline", () => ({ default: "data:image/png;base64,AA==" }));
vi.mock("@/assets/tray-icon-active.png?inline", () => ({ default: "data:image/png;base64,AQ==" }));

const panel = vi.hoisted(() => ({ show: vi.fn(), close: vi.fn(async () => undefined) }));
vi.mock("./trayPanel", () => ({ createPanel: () => panel }));
const { createTray, TRAY_ID } = await import("./tray");

const options = {
  tooltip: "only-mini-tool",
  onClick: () => undefined,
  onMenuAction: () => undefined,
};
const live = () => registry.trays.filter((tray) => !tray.closed).map((tray) => tray.id);

describe("createTray", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    registry.menus.length = 0;
    registry.trays.length = 0;
  });

  it("Windows 仅在浮层失败时创建临时菜单，下一次右键恢复浮层", async () => {
    vi.stubGlobal("navigator", { userAgent: "Windows" });
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const create = vi.spyOn(registry.TrayIcon, "new");
    panel.show.mockRejectedValueOnce(new Error("panel")).mockResolvedValue(undefined);
    try {
      const tray = await createTray(options);
      await tray.setMenu([{ kind: "item", id: "main", text: "打开" }]);
      expect(registry.menus).toHaveLength(0);
      const click = () =>
        create.mock.calls[0][0].action!({
          type: "Click",
          button: "Right",
          buttonState: "Up",
          position: { x: 0, y: 0 },
        });
      click();
      await vi.waitFor(() => expect(registry.menus[0]?.close).toHaveBeenCalledOnce());
      expect(registry.menus[0].popup).toHaveBeenCalledOnce();
      click();
      await vi.waitFor(() => expect(panel.show).toHaveBeenCalledTimes(2));
      expect(registry.menus).toHaveLength(1);
      await tray.close();
    } finally {
      vi.unstubAllGlobals();
      vi.restoreAllMocks();
    }
  });

  it("建新的之前先把同名的旧托盘收走", async () => {
    // 页面重载了两次：进程里留着两个回调已作废的托盘
    await registry.TrayIcon.new({ id: TRAY_ID });
    await registry.TrayIcon.new({ id: TRAY_ID });

    await createTray(options);

    expect(live()).toEqual([TRAY_ID]);
  });

  it("菜单替换失败时保留原菜单并释放新资源，重试成功后再释放旧菜单", async () => {
    const handle = await createTray(options);
    vi.spyOn(registry.TrayIcon.prototype, "setMenu").mockRejectedValueOnce(new Error("menu"));
    await expect(handle.setMenu([])).rejects.toThrow("menu");
    expect(registry.menus[0].close).not.toHaveBeenCalled();
    expect(registry.menus[1].close).toHaveBeenCalledOnce();
    await handle.setMenu([]);
    expect(registry.menus[0].close).toHaveBeenCalledOnce();
    await handle.close();
    expect(registry.menus[2].close).toHaveBeenCalledOnce();
  });

  it("图标更新失败后允许重试，相同状态不重复设置", async () => {
    const handle = await createTray(options);
    const set = vi
      .spyOn(registry.TrayIcon.prototype, "setIcon")
      .mockRejectedValueOnce(new Error("icon"));
    await expect(handle.setBusy(true)).rejects.toThrow("icon");
    await handle.setBusy(true);
    await handle.setBusy(true);
    expect(set).toHaveBeenCalledTimes(2);
  });

  it("没有旧托盘时只建一个", async () => {
    await createTray(options);

    expect(live()).toEqual([TRAY_ID]);
  });
});
