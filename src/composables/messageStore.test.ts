import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// store 用 window.setTimeout 排消失计时；node 环境没有 window，接到全局计时器上
vi.stubGlobal("window", {
  setTimeout: (fn: () => void, ms: number) => setTimeout(fn, ms),
});

const { useMessageStore } = await import("./messageStore");

function texts(store: ReturnType<typeof useMessageStore>): string[] {
  return store.messages.map((m) => m.text);
}

describe("messageStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("各类消息到点自动消失，错误留得久一些", () => {
    const store = useMessageStore();
    store.success("ok");
    store.error("bad");
    expect(texts(store)).toEqual(["ok", "bad"]);

    vi.advanceTimersByTime(2800);
    expect(texts(store)).toEqual(["bad"]);

    // 两条计时同时起算，到这里错误条已经过了 7999 毫秒
    vi.advanceTimersByTime(5199);
    expect(texts(store)).toEqual(["bad"]);
    vi.advanceTimersByTime(1);
    expect(texts(store)).toEqual([]);
  });

  it("显式传 duration 0 的才是常驻条", () => {
    const store = useMessageStore();
    const id = store.show({ type: "error", text: "stay", duration: 0 });

    vi.advanceTimersByTime(60_000);
    expect(texts(store)).toEqual(["stay"]);

    store.dismiss(id);
    expect(texts(store)).toEqual([]);
  });

  it("队列满了裁最旧的常驻条", () => {
    const store = useMessageStore();
    for (const text of ["e1", "e2", "e3", "e4"]) {
      store.show({ type: "error", text, duration: 0 });
    }
    expect(texts(store)).toEqual(["e2", "e3", "e4"]);
  });

  it("旧消息全是常驻条时，新来的普通条照样显示，临时条之间互相顶替", () => {
    const store = useMessageStore();
    for (const text of ["e1", "e2", "e3"]) {
      store.show({ type: "error", text, duration: 0 });
    }

    store.success("saved");
    expect(texts(store)).toEqual(["e1", "e2", "e3", "saved"]);

    // 多出来的那条照常到点消失
    vi.advanceTimersByTime(2800);
    expect(texts(store)).toEqual(["e1", "e2", "e3"]);

    store.success("saved again");
    store.success("saved thrice");
    // 新的临时条顶替上一条，不会越积越多
    expect(texts(store)).toEqual(["e1", "e2", "e3", "saved thrice"]);

    // 常驻条来时先裁临时条，再挤掉最旧的常驻条，守 3 条上限
    store.show({ type: "error", text: "e4", duration: 0 });
    expect(texts(store)).toEqual(["e2", "e3", "e4"]);
  });

  it("同 key 的重发顶替旧条，dismissByKey 一次撤掉", () => {
    const store = useMessageStore();
    store.show({ type: "error", text: "f1", duration: 0, key: "hotkey:a" });
    store.show({ type: "error", text: "f2", duration: 0, key: "hotkey:a" });
    store.show({ type: "error", text: "other", duration: 0 });
    expect(texts(store)).toEqual(["f2", "other"]);

    store.dismissByKey("hotkey:a");
    expect(texts(store)).toEqual(["other"]);
  });

  it("有非常驻的旧消息时优先裁它", () => {
    const store = useMessageStore();
    store.show({ type: "error", text: "stay", duration: 0 });
    store.info("i1");
    store.info("i2");

    store.warning("w");
    expect(texts(store)).toEqual(["stay", "i2", "w"]);
  });

  it("带 key 的重发顶替旧条；裁剪时排在普通条之后、常驻条之前", () => {
    const store = useMessageStore();
    store.show({ type: "info", text: "p1", key: "progress" });
    store.show({ type: "info", text: "p2", key: "progress" });
    expect(texts(store)).toEqual(["p2"]);

    // 普通条先裁，带 key 的留下
    store.show({ type: "error", text: "stay", duration: 0 });
    store.info("i1");
    store.warning("w");
    expect(texts(store)).toEqual(["p2", "stay", "w"]);

    // 普通条裁完了才轮到带 key 的，常驻条最后
    store.show({ type: "error", text: "stay2", duration: 0 });
    store.success("s");
    expect(texts(store)).toEqual(["stay", "stay2", "s"]);
  });

  it("同一拍连加多条：裁到上限，留下的各自计时", () => {
    const store = useMessageStore();
    for (const text of ["a", "b", "c", "d", "e"]) {
      store.success(text);
    }
    expect(texts(store)).toEqual(["c", "d", "e"]);

    vi.advanceTimersByTime(2799);
    expect(texts(store)).toEqual(["c", "d", "e"]);
    vi.advanceTimersByTime(1);
    expect(texts(store)).toEqual([]);
  });
});
