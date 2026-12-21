import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { LauncherCommand } from "@/api/types";
import type { LauncherItem } from "./launcherProtocol";

const {
  LAUNCHER_RECENT_KEY,
  LAUNCHER_RECENT_LIMIT,
  matchesQuery,
  rankItems,
  readRecentItems,
  rememberRecentItem,
} = await import("./launcherProtocol");

const run: LauncherCommand = { kind: "runScript", scriptId: 1 };

function item(id: string, extra: Partial<LauncherItem> = {}): LauncherItem {
  return { id, group: "script", title: id, command: run, ...extra };
}

const items = [
  item("日志清理", { description: "清掉旧日志", keywords: ["log", "cleanup"] }),
  item("格式转换", { pinned: true }),
  item("Backup", { group: "tool" }),
  item("检查更新", { group: "command" }),
];

describe("matchesQuery", () => {
  it("空查询全匹配；名称、描述、关键词不分大小写", () => {
    expect(matchesQuery(items[0], "")).toBe(true);
    expect(matchesQuery(items[0], "日志")).toBe(true);
    expect(matchesQuery(items[0], "CLEANUP")).toBe(true);
    expect(matchesQuery(items[2], "back")).toBe(true);
    expect(matchesQuery(items[0], "备份")).toBe(false);
  });

  it("空格分开的几个词都要出现，顺序不限", () => {
    expect(matchesQuery(items[0], "清理 旧日志")).toBe(true);
    expect(matchesQuery(items[0], "旧日志 清理")).toBe(true);
    expect(matchesQuery(items[0], "清理 备份")).toBe(false);
  });
});

describe("rankItems", () => {
  it("没有搜索词时按原顺序全列出", () => {
    expect(rankItems(items, ["检查更新"], "").map((entry) => entry.id)).toEqual(
      items.map((entry) => entry.id),
    );
  });

  it("有搜索词时先筛掉不匹配的，固定的排前，其余保持原顺序", () => {
    expect(rankItems(items, ["检查更新"], "日志").map((entry) => entry.id)).toEqual(["日志清理"]);
    const pool = [item("tool-a"), item("tool-b", { pinned: true }), item("tool-c"), item("other")];
    expect(rankItems(pool, [], "tool").map((entry) => entry.id)).toEqual([
      "tool-b",
      "tool-a",
      "tool-c",
    ]);
  });

  it("最近选中的排最前，优先于固定", () => {
    const pool = [item("tool-a"), item("tool-b", { pinned: true }), item("tool-c"), item("other")];
    expect(rankItems(pool, ["tool-c"], "tool").map((entry) => entry.id)).toEqual([
      "tool-c",
      "tool-b",
      "tool-a",
    ]);
  });
});

describe("最近选中", () => {
  beforeEach(() => {
    const store = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("新的在前，重复的只留一条，最多记 5 条", () => {
    let recent = rememberRecentItem([], "a");
    recent = rememberRecentItem(recent, "b");
    recent = rememberRecentItem(recent, "a");
    expect(recent).toEqual(["a", "b"]);
    for (let i = 0; i < LAUNCHER_RECENT_LIMIT + 2; i++) {
      recent = rememberRecentItem(recent, `n${i}`);
    }
    expect(recent).toHaveLength(LAUNCHER_RECENT_LIMIT);
    // 早先记的 a、b 已经被挤出去
    expect(recent).toEqual(["n6", "n5", "n4", "n3", "n2"]);
    localStorage.setItem(LAUNCHER_RECENT_KEY, JSON.stringify(recent));
    expect(readRecentItems()).toEqual(recent);
  });

  it("存的读不出来就当没有", () => {
    expect(readRecentItems()).toEqual([]);
    localStorage.setItem(LAUNCHER_RECENT_KEY, "{not json");
    expect(readRecentItems()).toEqual([]);
    localStorage.setItem(LAUNCHER_RECENT_KEY, JSON.stringify({ a: 1 }));
    expect(readRecentItems()).toEqual([]);
    localStorage.setItem(LAUNCHER_RECENT_KEY, JSON.stringify(["a", 1, null, "b"]));
    expect(readRecentItems()).toEqual(["a", "b"]);
  });
});
