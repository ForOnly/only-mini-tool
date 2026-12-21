import { beforeEach, describe, expect, it, vi } from "vitest";

// 插件替身：权限判断照它在 Windows 上的真实表现恒为 false
const plugin = vi.hoisted(() => ({
  isPermissionGranted: vi.fn(async () => false),
  sendNotification: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-notification", () => plugin);

const { notify } = await import("./notifications");

describe("notify", () => {
  beforeEach(() => {
    plugin.sendNotification.mockClear();
  });

  it("不问插件的权限判断，直接发", () => {
    notify("标题", "内容");
    expect(plugin.isPermissionGranted).not.toHaveBeenCalled();
    expect(plugin.sendNotification).toHaveBeenCalledWith({ title: "标题", body: "内容" });
  });
});
