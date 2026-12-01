import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

// 替身：一个带探针 store 的工具，用来观察关闭后状态是否换成新实例
const fake = await vi.hoisted(async () => {
  const { defineStore, createPinia } = await import("pinia");
  const { ref } = await import("vue");
  const useProbeStore = defineStore("probe", () => {
    const n = ref(0);
    return { n };
  });
  return {
    useProbeStore,
    pinia: createPinia(),
    session: { dispose: vi.fn(async () => {}) },
  };
});

// 会话清理走显式的 pinia 实例；每个用例换新的一份，状态不互相串
vi.mock("@/pinia", () => ({
  get pinia() {
    return fake.pinia;
  },
}));

vi.mock("@/tools/registry", () => ({
  tools: [
    {
      id: "t",
      labelKey: "tools.t",
      icon: {},
      order: 0,
      routes: [],
      persistOnDeactivate: true,
      session: fake.session,
      stores: [fake.useProbeStore],
    },
  ],
}));

const { useToolSessionStore } = await import("@/platform/toolSessionStore");

describe("toolSessionStore", () => {
  beforeEach(() => {
    fake.pinia = createPinia();
    setActivePinia(fake.pinia);
    fake.session.dispose.mockClear();
  });

  it("关闭：调会话清理并销毁登记的 store，之后再取是全新实例", async () => {
    const probe = fake.useProbeStore();
    probe.n = 5;
    const session = useToolSessionStore();
    await session.open("t");
    await session.dispose("t");
    expect(fake.session.dispose).toHaveBeenCalledTimes(1);
    expect(session.isRunning("t")).toBe(false);
    expect(session.activeToolId).toBeNull();
    expect(fake.useProbeStore()).not.toBe(probe);
    expect(fake.useProbeStore().n).toBe(0);
  });

  it("保活的工具回桌面不关闭", async () => {
    const session = useToolSessionStore();
    const probe = fake.useProbeStore();
    await session.open("t");
    await session.deactivate();
    expect(session.isRunning("t")).toBe(true);
    expect(fake.session.dispose).not.toHaveBeenCalled();
    expect(fake.useProbeStore()).toBe(probe);
  });

  it("未运行的工具关闭是空操作", async () => {
    await useToolSessionStore().dispose("t");
    expect(fake.session.dispose).not.toHaveBeenCalled();
  });

  it("销毁进行中再次打开，等销毁结束才是新会话", async () => {
    let finish!: () => void;
    fake.session.dispose.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          finish = resolve;
        }),
    );
    const session = useToolSessionStore();
    await session.open("t");
    const first = fake.useProbeStore();
    const disposing = session.dispose("t");
    await vi.waitFor(() => expect(session.isDisposing("t")).toBe(true));
    const reopening = session.open("t");
    finish();
    await Promise.all([disposing, reopening]);
    expect(session.isRunning("t")).toBe(true);
    expect(session.isDisposing("t")).toBe(false);
    expect(session.activeToolId).toBe("t");
    expect(fake.useProbeStore()).not.toBe(first);
  });
});
