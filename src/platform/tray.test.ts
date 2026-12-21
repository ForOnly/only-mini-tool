import { beforeEach, describe, expect, it, vi } from "vitest";

/** 托盘登记表替身，行为照 Tauri 来：登记跟着进程走，按登记名查到的是最早的那个，关掉才移除 */
const registry = vi.hoisted(() => {
  const trays: { rid: number; id: string; closed: boolean }[] = [];
  let nextRid = 1;
  class TrayIcon {
    rid: number;
    id: string;

    constructor(rid: number, id: string) {
      this.rid = rid;
      this.id = id;
    }

    static async new(options: { id?: string }) {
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
  return { trays, TrayIcon };
});

vi.mock("@tauri-apps/api/tray", () => ({ TrayIcon: registry.TrayIcon }));
vi.mock("@tauri-apps/api/menu", () => ({
  Menu: { new: async () => ({ close: async () => undefined }) },
}));
vi.mock("@/assets/tray-icon.png?inline", () => ({ default: "data:image/png;base64,AA==" }));
vi.mock("@/assets/tray-icon-active.png?inline", () => ({ default: "data:image/png;base64,AQ==" }));

const { createTray, TRAY_ID } = await import("./tray");

const options = {
  tooltip: "only-mini-tool",
  onClick: () => undefined,
  onMenuAction: () => undefined,
};
const live = () => registry.trays.filter((tray) => !tray.closed).map((tray) => tray.id);

describe("createTray", () => {
  beforeEach(() => {
    registry.trays.length = 0;
  });

  it("建新的之前先把同名的旧托盘收走", async () => {
    // 页面重载了两次：进程里留着两个回调已作废的托盘
    await registry.TrayIcon.new({ id: TRAY_ID });
    await registry.TrayIcon.new({ id: TRAY_ID });

    await createTray(options);

    expect(live()).toEqual([TRAY_ID]);
  });

  it("没有旧托盘时只建一个", async () => {
    await createTray(options);

    expect(live()).toEqual([TRAY_ID]);
  });
});
