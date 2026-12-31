import { beforeEach, afterEach, expect, it, vi } from "vitest";
import { useLauncherWindow } from "./useLauncherWindow";

const fake = vi.hoisted(() => ({
  mount: vi.fn(),
  unmount: vi.fn(),
  listen: vi.fn(),
  send: vi.fn(),
  hide: vi.fn(),
  onFocusChanged: vi.fn(),
  isFocused: vi.fn(),
  stop: vi.fn(),
}));
vi.mock("vue", async (original) => ({
  ...(await original<typeof import("vue")>()),
  onMounted: fake.mount,
  onBeforeUnmount: fake.unmount,
}));
vi.mock("@tauri-apps/api/event", () => ({
  emit: async () => {},
  emitTo: fake.send,
  listen: fake.listen,
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => fake,
  currentMonitor: async () => ({
    workArea: { position: { y: 0 }, size: { height: 1000 } },
    scaleFactor: 1,
  }),
}));
vi.mock("@/platform/quickLauncher", () => ({
  LAUNCHER_WIDTH: 720,
  launcherWidth: () => 720,
  launcherTop: () => 100,
}));
vi.mock("@/platform/events", () => ({ onInterWindowEvent: async () => fake.stop }));

const options = {
  rows: () => [],
  receive: vi.fn(),
  reset: vi.fn(),
  focus: vi.fn(),
  error: vi.fn(),
};
const accepted = vi.fn();
const command = { kind: "settings", section: "about" } as const;
const focus = (payload: boolean) => fake.onFocusChanged.mock.calls[0][0]({ payload });
const ack = (index = 0) =>
  fake.listen.mock.calls[0][1]({ payload: fake.send.mock.calls[index][2].requestId });
beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  fake.send.mockResolvedValue(undefined);
  fake.hide.mockResolvedValue(undefined);
  fake.listen.mockResolvedValue(fake.stop);
  fake.onFocusChanged.mockResolvedValue(fake.stop);
  fake.isFocused.mockResolvedValue(true);
});
afterEach(() => {
  fake.unmount.mock.calls[0][0]();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it("焦点事件与初始查询重叠时只初始化一次，旧回执不关闭新窗口", async () => {
  fake.isFocused.mockImplementationOnce(async () => {
    focus(true);
    return true;
  });
  const { submit } = useLauncherWindow(options);
  await fake.mount.mock.calls[0][0]();
  focus(true);
  expect(options.focus).toHaveBeenCalledTimes(1);
  submit(command, accepted);
  submit(command, accepted);
  expect(fake.send).toHaveBeenCalledTimes(1);
  expect(accepted).not.toHaveBeenCalled();
  focus(false);
  focus(true);
  ack();
  ack();
  expect(accepted).toHaveBeenCalledTimes(1);
  expect(fake.hide).toHaveBeenCalledTimes(1);
});

it("发送失败与超时保留输入，延迟回执不会确认下一条命令", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const { submit } = useLauncherWindow(options);
  await fake.mount.mock.calls[0][0]();
  fake.send.mockRejectedValueOnce(new Error("offline"));
  submit(command, accepted);
  await vi.advanceTimersByTimeAsync(0);
  expect(options.error).toHaveBeenCalledWith("deliveryFailed");
  submit(command, accepted);
  await vi.advanceTimersByTimeAsync(3000);
  expect(options.error).toHaveBeenCalledWith("unconfirmed");
  expect(fake.hide).not.toHaveBeenCalled();
  submit(command, accepted);
  ack(1);
  expect(accepted).not.toHaveBeenCalled();
  ack(2);
  expect(accepted).toHaveBeenCalledTimes(1);
  expect(fake.hide).toHaveBeenCalledTimes(1);
});
