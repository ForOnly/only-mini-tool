import { createPinia, setActivePinia } from "pinia";
import { reactive, nextTick } from "vue";
import { it, expect, vi, beforeEach, afterEach } from "vitest";
import { useTrayStore } from "./trayStore";

const tray = { setMenu: vi.fn(), setTooltip: vi.fn(), setBusy: vi.fn(), close: vi.fn() };
const messages = { report: vi.fn(), dismissByKey: vi.fn() };
const activity = reactive({ running: [], count: 0, trayTooltip: "idle" });
vi.mock("@/platform/tray", () => ({ createTray: async () => tray }));
vi.mock("@/platform/activityStore", () => ({ useActivityStore: () => activity }));
vi.mock("@/platform/scriptDirectoryStore", () => ({
  useScriptDirectoryStore: () => ({ pinned: () => [] }),
}));
vi.mock("@/platform/launcherStore", () => ({ useLauncherStore: () => ({}) }));
vi.mock("@/platform/mainWindow", () => ({}));
vi.mock("@/platform/hotkeys", () => ({}));
vi.mock("@/api/system", () => ({}));
vi.mock("@/shell/exitStore", () => ({ useExitStore: () => ({}) }));
vi.mock("@/composables/appSettingsStore", () => ({ useAppSettingsStore: () => ({}) }));
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => messages }));
vi.mock("@/i18n", () => ({ i18n: { global: { t: (key: string) => key } } }));

beforeEach(() => {
  vi.useFakeTimers();
  vi.resetAllMocks();
  setActivePinia(createPinia());
  activity.trayTooltip = "idle";
});
afterEach(() => {
  vi.useRealTimers();
});

it("刷新失败期间状态变化，重试只应用最新值", async () => {
  const store = useTrayStore();
  await store.init();
  tray.setTooltip.mockRejectedValueOnce(new Error("busy"));
  activity.trayTooltip = "first";
  await vi.advanceTimersByTimeAsync(0);
  activity.trayTooltip = "second";
  await nextTick();
  activity.trayTooltip = "latest";
  await vi.advanceTimersByTimeAsync(150);
  expect(tray.setTooltip.mock.calls).toEqual([["first"], ["latest"]]);
  expect(messages.report).not.toHaveBeenCalled();
  await store.close();
});

it("持续失败时限制重试，后续状态变化可恢复", async () => {
  const store = useTrayStore();
  await store.init();
  tray.setTooltip.mockRejectedValue(new Error("offline"));
  activity.trayTooltip = "first";
  await vi.runAllTimersAsync();
  expect(tray.setTooltip).toHaveBeenCalledTimes(3);
  expect(messages.report).toHaveBeenCalledOnce();
  tray.setTooltip.mockResolvedValue(undefined);
  activity.trayTooltip = "next";
  await vi.advanceTimersByTimeAsync(0);
  expect(tray.setTooltip).toHaveBeenLastCalledWith("next");
  expect(messages.dismissByKey).toHaveBeenCalledTimes(2);
  await store.close();
});
