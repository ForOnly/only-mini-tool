import { afterEach, describe, expect, it, vi } from "vitest";
import { useFrameDrag } from "./useFrameDrag";

const lifecycle = vi.hoisted(() => ({ onBeforeUnmount: vi.fn(), onDeactivated: vi.fn() }));
vi.mock("vue", () => lifecycle);

function setup() {
  let frame: FrameRequestCallback | undefined;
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
  const target = Object.assign(new EventTarget(), {
    setPointerCapture: vi.fn(),
    hasPointerCapture: () => true,
    releasePointerCapture: vi.fn(),
  });
  const start = useFrameDrag();
  const move = vi.fn();
  const finish = vi.fn();
  const send = (type: string, x: number, y: number, id = 1) =>
    target.dispatchEvent(
      Object.assign(new Event(type), {
        pointerId: id,
        clientX: x,
        clientY: y,
        isPrimary: true,
        button: 0,
      }),
    );
  target.addEventListener("pointerdown", (e) => start(e as PointerEvent, move, finish));
  send("pointerdown", 10, 20);
  return { send, move, finish, tick: () => frame?.(16) };
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe("拖动帧调度", () => {
  it("合并同一帧的指针移动，忽略其他指针", () => {
    const { send, move, tick } = setup();
    send("pointermove", 15, 22);
    send("pointermove", 41, 7);
    send("pointermove", 100, 100, 2);
    expect(requestAnimationFrame).toHaveBeenCalledTimes(1);
    expect(move).not.toHaveBeenCalled();
    tick();
    expect(move).toHaveBeenCalledWith(31, -13);
    send("pointermove", 44, 30);
    tick();
    expect(move).toHaveBeenLastCalledWith(34, 10);
  });
  it.each(["pointerup", "pointercancel", "lostpointercapture"])(
    "%s 在下一帧前到来时只提交一次",
    (type) => {
      const { send, move, tick, finish } = setup();
      send("pointermove", 20, 50);
      send(type, 20, 50, 2);
      expect(finish).not.toHaveBeenCalled();
      send(type, 20, 50);
      send("pointermove", 33, 55);
      send("lostpointercapture", 20, 50);
      tick();
      expect(move).toHaveBeenCalledTimes(1);
      expect(move).toHaveBeenCalledWith(10, 30);
      expect(finish).toHaveBeenCalledTimes(1);
    },
  );
  it("切走页面再卸载时不遗留帧与监听", () => {
    const { send, move, tick, finish } = setup();
    send("pointermove", 11, 12);
    lifecycle.onDeactivated.mock.calls[0][0]();
    lifecycle.onBeforeUnmount.mock.calls[0][0]();
    send("pointermove", 52, 64);
    tick();
    expect(move).toHaveBeenCalledTimes(1);
    expect(finish).toHaveBeenCalledTimes(1);
  });
});
