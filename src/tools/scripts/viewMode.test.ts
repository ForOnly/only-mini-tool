import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { loadMode, removeMode, saveMode } = await import("./viewMode");

describe("viewMode", () => {
  beforeEach(() => {
    const store = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
      removeItem: (key: string) => void store.delete(key),
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("没记过的脚本进运行模式，记过的按记的来", () => {
    expect(loadMode(1)).toBe("run");
    saveMode(1, "edit");
    saveMode(2, "run");
    expect(loadMode(1)).toBe("edit");
    expect(loadMode(2)).toBe("run");
  });

  it("存的不是认识的值回到运行模式；删除脚本时一并清掉", () => {
    localStorage.setItem("scripts.mode.3", "something-else");
    expect(loadMode(3)).toBe("run");

    saveMode(4, "edit");
    removeMode(4);
    expect(loadMode(4)).toBe("run");
  });

  it("存储不可用时读回到运行模式，写不抛错", () => {
    vi.stubGlobal("localStorage", {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
      removeItem: () => {
        throw new Error("denied");
      },
    });
    expect(loadMode(5)).toBe("run");
    expect(() => saveMode(5, "edit")).not.toThrow();
    expect(() => removeMode(5)).not.toThrow();
  });
});
