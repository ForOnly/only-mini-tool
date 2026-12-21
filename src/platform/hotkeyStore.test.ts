import { createPinia, disposePinia, setActivePinia, type Pinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** 快捷键登记表替身，行为照 Tauri 来：登记跟着进程走，同一个键登记两次会被拒绝 */
const plugin = vi.hoisted(() => {
  const registered = new Set<string>();
  return {
    registered,
    isRegistered: vi.fn(async (hotkey: string) => registered.has(hotkey)),
    register: vi.fn(async (hotkey: string) => {
      if (registered.has(hotkey)) throw new Error(`already registered: ${hotkey}`);
      registered.add(hotkey);
    }),
    unregister: vi.fn(async (hotkey: string) => {
      registered.delete(hotkey);
    }),
    unregisterAll: vi.fn(async () => {
      registered.clear();
    }),
  };
});
vi.mock("@tauri-apps/plugin-global-shortcut", () => plugin);

// 得是响应式的：store 用 computed 推「应该登记的全集」，普通对象改了它不会重算
const settings = await vi.hoisted(async () => {
  const { reactive } = await import("vue");
  return reactive({ launcherHotkey: "control+alt+Space", setLauncherHotkey: vi.fn() });
});
const message = vi.hoisted(() => ({ error: vi.fn(), report: vi.fn(), dismissByKey: vi.fn() }));
vi.mock("@/composables/appSettingsStore", () => ({ useAppSettingsStore: () => settings }));
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => message }));
vi.mock("@/platform/launcherStore", () => ({
  useLauncherStore: () => ({ dispatch: vi.fn() }),
}));
vi.mock("@/platform/scriptDirectoryStore", () => ({
  useScriptDirectoryStore: () => ({ list: [], refresh: vi.fn(async () => undefined) }),
}));

const { useHotkeyStore } = await import("./hotkeyStore");

describe("hotkeyStore", () => {
  let pinia: Pinia;

  beforeEach(() => {
    pinia = createPinia();
    setActivePinia(pinia);
    plugin.registered.clear();
    plugin.register.mockClear();
    plugin.unregisterAll.mockClear();
    plugin.unregister.mockClear();
    message.error.mockClear();
    message.report.mockClear();
    message.dismissByKey.mockClear();
    settings.setLauncherHotkey.mockReset().mockImplementation(async (value: string) => {
      settings.launcherHotkey = value;
    });
    settings.launcherHotkey = "control+alt+Space";
  });

  afterEach(() => {
    // 上一轮的 store 还在看着设置：dispose 掉，免得它替下一轮用例去对齐
    disposePinia(pinia);
  });

  it("启动时放掉进程里残留的登记，再按当前设置重新登记", async () => {
    // 页面重载前的登记还在，回调已经作废
    plugin.registered.add("control+alt+Space");

    const store = useHotkeyStore();
    await store.init();

    expect(plugin.unregisterAll).toHaveBeenCalledBefore(plugin.register);
    expect(store.registered.get("app:launcher")).toBe("control+alt+Space");
    expect([...plugin.registered]).toEqual(["control+alt+Space"]);
    expect(message.error).not.toHaveBeenCalled();
  });

  it("登记失败：常驻提示以登记名为 key，登记成功了就把提示撤掉", async () => {
    // 这个键被别的软件占着
    const occupied = vi.spyOn(plugin, "register").mockRejectedValue(new Error("taken"));

    const store = useHotkeyStore();
    await store.init();
    expect(message.error).toHaveBeenCalledTimes(1);
    expect(message.error.mock.calls[0][1]).toEqual({ duration: 0, key: "hotkey:app:launcher" });
    expect(message.dismissByKey).not.toHaveBeenCalled();

    occupied.mockRestore();
    await store.sync();
    expect(store.registered.get("app:launcher")).toBe("control+alt+Space");
    expect(message.dismissByKey).toHaveBeenCalledWith("hotkey:app:launcher");
  });

  it("一次对齐失败不拖住后面的对齐：注销报错也接着往下登记", async () => {
    const store = useHotkeyStore();
    await store.init();
    // 放掉全部时中途失败过：这个键在系统里其实已经不在了
    const gone = vi.spyOn(plugin, "unregister").mockRejectedValueOnce(new Error("not registered"));

    settings.launcherHotkey = "control+alt+K";
    await store.sync();
    expect(message.report).toHaveBeenCalled();
    expect(store.registered.get("app:launcher")).toBe("control+alt+K");

    gone.mockRestore();
    settings.launcherHotkey = "control+alt+J";
    await store.sync();
    expect(plugin.unregister).toHaveBeenLastCalledWith("control+alt+K");
    expect(store.registered.get("app:launcher")).toBe("control+alt+J");
  });

  it("键被占用的提示在不要这个键时撤掉", async () => {
    const taken = vi.spyOn(plugin, "register").mockRejectedValue(new Error("taken"));
    const store = useHotkeyStore();
    await store.init();
    expect(message.error).toHaveBeenCalledTimes(1);
    taken.mockRestore();

    settings.launcherHotkey = "";
    await store.sync();
    expect(message.dismissByKey).toHaveBeenCalledWith("hotkey:app:launcher");
    // 不要这个键了，也就不再尝试登记
    expect(plugin.register).not.toHaveBeenCalled();
  });

  it("改键后被占用：设置换回原值，并把原因报出来", async () => {
    const store = useHotkeyStore();
    await store.init();

    // 新键被别的软件占着
    plugin.registered.add("control+alt+K");
    message.error.mockClear();
    message.dismissByKey.mockClear();
    const ok = await store.changeAppHotkey("launcher", "control+alt+K");

    expect(ok).toBe(false);
    expect(settings.launcherHotkey).toBe("control+alt+Space");
    expect(store.registered.get("app:launcher")).toBe("control+alt+Space");
    // 换回去时旧键登记成功，失败提示被撤掉
    expect(message.dismissByKey).toHaveBeenCalledWith("hotkey:app:launcher");
    // 原因由 changeAppHotkey 挂回去：仍以登记名为 key，常驻到用户换了能用的键或清空
    const last = message.error.mock.calls[message.error.mock.calls.length - 1];
    expect(last[1]).toEqual({ duration: 0, key: "hotkey:app:launcher" });
  });

  it("放掉全部时中途失败，登记表照样清空", async () => {
    const store = useHotkeyStore();
    await store.init();
    vi.spyOn(plugin, "unregisterAll").mockRejectedValue(new Error("half way"));

    await expect(store.releaseAll()).rejects.toThrow("half way");
    expect(store.registered.size).toBe(0);
  });
});
