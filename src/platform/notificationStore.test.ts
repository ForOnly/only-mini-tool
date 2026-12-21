import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

const windows = vi.hoisted(() => ({ getAllWebviewWindows: vi.fn() }));
vi.mock("@tauri-apps/api/webviewWindow", () => windows);

const platform = vi.hoisted(() => ({ notify: vi.fn(async () => undefined) }));
vi.mock("@/platform/notifications", () => platform);

const api = vi.hoisted(() => ({
  getSetting: vi.fn(async () => null),
  setSetting: vi.fn(async () => undefined),
  getNotificationState: vi.fn(async () => ({ systemEnabled: true })),
  getAutostart: vi.fn(),
  setAutostart: vi.fn(),
}));
vi.mock("@/api/settings", () => ({ getSetting: api.getSetting, setSetting: api.setSetting }));
vi.mock("@/api/system", () => ({
  getAutostart: api.getAutostart,
  setAutostart: api.setAutostart,
  getNotificationState: api.getNotificationState,
}));

const { useNotificationStore } = await import("./notificationStore");
const { useAppSettingsStore } = await import("@/composables/appSettingsStore");

function focused(label: string, value: boolean) {
  return { label, isFocused: async () => value };
}

describe("notificationStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    platform.notify.mockClear();
    windows.getAllWebviewWindows.mockReset();
    windows.getAllWebviewWindows.mockResolvedValue([]);
  });

  it("后台结果：没有窗口在前台才发", async () => {
    const store = useNotificationStore();

    windows.getAllWebviewWindows.mockResolvedValue([focused("main", true)]);
    await store.background("script", "t", "b");
    expect(platform.notify).not.toHaveBeenCalled();

    windows.getAllWebviewWindows.mockResolvedValue([
      focused("main", false),
      focused("editor-script-1", true),
    ]);
    await store.background("script", "t", "b");
    expect(platform.notify).not.toHaveBeenCalled();

    windows.getAllWebviewWindows.mockResolvedValue([focused("main", false)]);
    await store.background("script", "t", "b");
    expect(platform.notify).toHaveBeenCalledWith("t", "b");
  });

  it("分类关了或总开关关了都不发", async () => {
    const store = useNotificationStore();
    const settings = useAppSettingsStore();

    settings.notify.script = false;
    await store.background("script", "t", "b");
    expect(platform.notify).not.toHaveBeenCalled();

    settings.notify.script = true;
    settings.notify.all = false;
    await store.background("script", "t", "b");
    expect(platform.notify).not.toHaveBeenCalled();
  });

  it("人可能本来就不在的提醒不看焦点，只看总开关", async () => {
    const store = useNotificationStore();
    const settings = useAppSettingsStore();

    windows.getAllWebviewWindows.mockResolvedValue([focused("main", true)]);
    await store.push(null, "t", "b");
    expect(platform.notify).toHaveBeenCalledWith("t", "b");

    settings.notify.all = false;
    await store.push(null, "t", "b");
    expect(platform.notify).toHaveBeenCalledTimes(1);
  });
});
