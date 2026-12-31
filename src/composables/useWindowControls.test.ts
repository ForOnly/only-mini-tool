import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useWindowControls } from "./useWindowControls";

const lifecycle = vi.hoisted(() => ({ onMounted: vi.fn(), onUnmounted: vi.fn() }));
const win = vi.hoisted(() => ({ isMaximized: vi.fn(), onResized: vi.fn() }));
vi.mock("vue", async (importOriginal) => ({
  ...(await importOriginal<typeof import("vue")>()),
  ...lifecycle,
}));
vi.mock("vue-i18n", () => ({ useI18n: () => ({ t: vi.fn() }) }));
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => ({ error: vi.fn() }) }));
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => win }));

describe("窗口状态同步", () => {
  const stop = vi.fn();
  let frame: FrameRequestCallback | undefined;
  beforeEach(() => {
    win.isMaximized.mockResolvedValue(false);
    win.onResized.mockResolvedValue(stop);
    vi.stubGlobal(
      "requestAnimationFrame",
      vi.fn((fn: FrameRequestCallback) => {
        frame = fn;
        return 1;
      }),
    );
    vi.stubGlobal(
      "cancelAnimationFrame",
      vi.fn(() => {
        frame = undefined;
      }),
    );
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.clearAllMocks();
    frame = undefined;
  });
  it("连续缩放合并到一帧，卸载时取消刷新和订阅", async () => {
    const { isMaximized } = useWindowControls();
    await lifecycle.onMounted.mock.calls[0][0]();
    const resize = win.onResized.mock.calls[0][0];
    win.isMaximized.mockResolvedValue(true);
    resize();
    resize();
    resize();
    expect(requestAnimationFrame).toHaveBeenCalledOnce();
    frame?.(16);
    await Promise.resolve();
    expect(win.isMaximized).toHaveBeenCalledTimes(2);
    expect(isMaximized.value).toBe(true);
    resize();
    lifecycle.onUnmounted.mock.calls[0][0]();
    expect(frame).toBeUndefined();
    expect(stop).toHaveBeenCalledOnce();
  });
  it("订阅完成前窗口已销毁时立即解除监听", async () => {
    useWindowControls();
    const mounting = lifecycle.onMounted.mock.calls[0][0]();
    lifecycle.onUnmounted.mock.calls[0][0]();
    await mounting;
    expect(stop).toHaveBeenCalledOnce();
  });
});
