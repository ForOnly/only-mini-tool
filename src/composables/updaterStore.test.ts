import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi, type Mock } from "vitest";

import type { DownloadEvent, Update } from "@tauri-apps/plugin-updater";

const plugin = vi.hoisted(() => ({ check: vi.fn() }));
vi.mock("@tauri-apps/plugin-updater", () => plugin);
const api = vi.hoisted(() => ({ isInstalledBuild: vi.fn() }));
vi.mock("@/api/updater", () => api);

const { useUpdaterStore } = await import("./updaterStore");

/** 更新插件返回的句柄替身：store 只用到这几个成员 */
type FakeUpdate = Pick<Update, "currentVersion" | "version" | "date" | "body"> & {
  close: Mock<() => Promise<void>>;
  download: Mock<(onEvent: (event: DownloadEvent) => void) => Promise<void>>;
  install: Mock<() => Promise<void>>;
};

function fakeUpdate(): FakeUpdate {
  return {
    currentVersion: "0.3.5",
    version: "0.4.0",
    date: "2026-12-16T00:00:00Z",
    body: "### 新功能\n- 自动更新",
    close: vi.fn(async () => undefined),
    download: vi.fn(async () => undefined),
    install: vi.fn(async () => undefined),
  };
}

describe("updaterStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    plugin.check.mockReset();
    plugin.check.mockResolvedValue(null);
  });

  it("有新版本时记下版本、日期和说明", async () => {
    plugin.check.mockResolvedValue(fakeUpdate());
    const store = useUpdaterStore();

    await store.check();

    expect(store.status).toBe("available");
    expect(store.version).toBe("0.4.0");
    expect(store.date).toBe("2026-12-16T00:00:00Z");
    expect(store.notes).toBe("### 新功能\n- 自动更新");
    expect(store.failure).toBeNull();
  });

  it("没有新版本时回到最新状态，上一轮的更新句柄随之关掉", async () => {
    const first = fakeUpdate();
    plugin.check.mockResolvedValueOnce(first).mockResolvedValueOnce(null);
    const store = useUpdaterStore();
    await store.check();

    await store.check();

    expect(store.status).toBe("upToDate");
    expect(store.version).toBe("");
    expect(first.close).toHaveBeenCalledTimes(1);
  });

  it("检查失败时记下原因，不向外抛", async () => {
    plugin.check.mockRejectedValue("dns error");
    const store = useUpdaterStore();

    await expect(store.check()).resolves.toBeUndefined();

    expect(store.status).toBe("error");
    expect(store.failure).toEqual({ stage: "check", detail: "dns error" });
  });

  it("检查进行中不重复发起", async () => {
    let finish!: (update: null) => void;
    plugin.check.mockImplementation(() => new Promise<null>((resolve) => (finish = resolve)));
    const store = useUpdaterStore();

    const first = store.check();
    await store.check();
    expect(plugin.check).toHaveBeenCalledTimes(1);

    finish(null);
    await first;
    expect(store.status).toBe("upToDate");
  });

  it("安装时累加进度，失败后回到可重试并记下原因", async () => {
    const update = fakeUpdate();
    update.download.mockImplementation(async (onEvent) => {
      onEvent({ event: "Started", data: { contentLength: 100 } });
      onEvent({ event: "Progress", data: { chunkLength: 40 } });
      throw "signature verification failed";
    });
    plugin.check.mockResolvedValue(update);
    const store = useUpdaterStore();
    await store.check();

    await store.install();

    expect(store.downloaded).toBe(40);
    expect(store.total).toBe(100);
    expect(store.status).toBe("available");
    expect(store.failure).toEqual({ stage: "install", detail: "signature verification failed" });
  });

  it("下载完成后先收尾再交给安装器", async () => {
    const order: string[] = [];
    const update = fakeUpdate();
    update.download.mockImplementation(async () => {
      order.push("download");
    });
    update.install.mockImplementation(async () => {
      order.push("install");
    });
    plugin.check.mockResolvedValue(update);
    const store = useUpdaterStore();
    await store.check();

    await store.install(async () => {
      order.push("prepare");
    });

    expect(order).toEqual(["download", "prepare", "install"]);
    expect(update.install).toHaveBeenCalledTimes(1);
  });

  it("收尾出错就不交给安装器", async () => {
    const update = fakeUpdate();
    plugin.check.mockResolvedValue(update);
    const store = useUpdaterStore();
    await store.check();

    await store.install(async () => {
      throw "terminal still running";
    });

    expect(update.install).not.toHaveBeenCalled();
    expect(store.status).toBe("available");
    expect(store.failure).toEqual({ stage: "install", detail: "terminal still running" });
  });

  it("没有可装的更新时安装是空操作", async () => {
    const store = useUpdaterStore();

    await store.install();

    expect(store.status).toBe("idle");
  });
});
