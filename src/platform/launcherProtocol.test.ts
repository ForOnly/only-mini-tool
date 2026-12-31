import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { searchMatcher } from "@/utils/search";
import type { LauncherCommand } from "@/api/types";
import type { LauncherItem, LauncherRow } from "./launcherProtocol";

const {
  buildRows,
  DEFAULT_GROUP_LIMIT,
  keptIndex,
  LAUNCHER_RECENT_KEY,
  LAUNCHER_RECENT_LIMIT,
  parseGroupLimit,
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

// 五种类型都有的清单，按主窗口发出的顺序：运行中 → 脚本 → 工具 → 命令 → 设置
const pool: LauncherItem[] = [
  item("r1", { group: "running" }),
  item("r2", { group: "running" }),
  item("r3", { group: "running" }),
  item("s1"),
  item("s2", { pinned: true }),
  item("s3"),
  item("s4"),
  item("s5"),
  item("s6"),
  item("s7"),
  item("t1", { group: "tool" }),
  item("t2", { group: "tool" }),
  ...["c1", "c2", "c3", "c4", "c5", "c6"].map((id) => item(id, { group: "command" })),
  ...["g1", "g2", "g3", "g4", "g5", "g6"].map((id) => item(id, { group: "settings" })),
];

describe("searchMatcher", () => {
  it("设置搜索只需分区名和关键词，支持跨字段组合", () => {
    const section = { title: "通用", keywords: ["设置", "开机自启 Windows 托盘"] };
    expect(searchMatcher(" windows   通用 ")(section)).toBe(true);
    expect(searchMatcher("托盘 快捷键")(section)).toBe(false);
  });
  it("空查询全匹配；名称、描述、关键词不分大小写", () => {
    expect(searchMatcher("")(items[0])).toBe(true);
    expect(searchMatcher("日志")(items[0])).toBe(true);
    expect(searchMatcher("CLEANUP")(items[0])).toBe(true);
    expect(searchMatcher("back")(items[2])).toBe(true);
    expect(searchMatcher("备份")(items[0])).toBe(false);
  });

  it("空格分开的几个词都要出现，顺序不限", () => {
    expect(searchMatcher("清理 旧日志")(items[0])).toBe(true);
    expect(searchMatcher("旧日志 清理")(items[0])).toBe(true);
    expect(searchMatcher("清理 备份")(items[0])).toBe(false);
  });
});

describe("rankItems", () => {
  it("完整名称和前缀优先于最近使用的关键词匹配", () => {
    const candidates = [
      item("转换", { keywords: ["abc"], pinned: true }),
      item("abc files"),
      item("ABC"),
    ];
    expect(rankItems(candidates, ["转换"], " abc ").map((entry) => entry.id)).toEqual([
      "ABC",
      "abc files",
      "转换",
    ]);
  });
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

describe("buildRows", () => {
  /** 行的提纲：标题写成 #类型:收起几条，条目写 id */
  function outline(rows: LauncherRow[]): string[] {
    return rows.map((row) => (row.kind === "header" ? `#${row.group}:${row.hidden}` : row.id));
  }
  /** 没有收起的时，标题后面的 :0 不写 */
  function outlineNoHidden(rows: LauncherRow[]): string[] {
    return outline(rows).map((line) => line.replace(/:0$/, ""));
  }

  it("「全部」、没有搜索词：每一类先出一行标题；运行中的不限额，其余每种取前 N 条，收起的条数记在标题上", () => {
    expect(outline(buildRows(pool, [], "", "all", 5))).toEqual([
      "#running:0",
      "r1",
      "r2",
      "r3",
      "#script:2",
      "s1",
      "s2",
      "s3",
      "s4",
      "s5",
      "#tool:0",
      "t1",
      "t2",
      "#command:1",
      "c1",
      "c2",
      "c3",
      "c4",
      "c5",
      "#settings:1",
      "g1",
      "g2",
      "g3",
      "g4",
      "g5",
    ]);
  });

  it("标题行记着它收起的第一条；没有收起的记 null", () => {
    const headers = buildRows(pool, [], "", "all", 5).filter(
      (row): row is Extract<LauncherRow, { kind: "header" }> => row.kind === "header",
    );
    expect(headers.map((row) => [row.group, row.next])).toEqual([
      ["running", null],
      ["script", "s6"],
      ["tool", null],
      ["command", "c6"],
      ["settings", "g6"],
    ]);
  });

  it("某种恰好 N 条、或不到 N 条时没有收起的；数量设成 0 是不限", () => {
    const expected = [
      "#running",
      "r1",
      "r2",
      "r3",
      "#script",
      "s1",
      "s2",
      "s3",
      "s4",
      "s5",
      "s6",
      "s7",
      "#tool",
      "t1",
      "t2",
      "#command",
      "c1",
      "c2",
      "c3",
      "c4",
      "c5",
      "c6",
      "#settings",
      "g1",
      "g2",
      "g3",
      "g4",
      "g5",
      "g6",
    ];
    expect(outlineNoHidden(buildRows(pool, [], "", "all", 7))).toEqual(expected);
    expect(outlineNoHidden(buildRows(pool, [], "", "all", 20))).toEqual(expected);
    expect(outlineNoHidden(buildRows(pool, [], "", "all", 0))).toEqual(expected);
  });

  it("有搜索词：同一类归拢在一起、按类型的顺序排，类内先按最近选中与固定排序，再每种取前 N 条", () => {
    const mixed = [
      item("x-a", { pinned: true }),
      item("y", { group: "tool" }),
      item("x-b", { group: "settings" }),
      item("x-c"),
      item("x-d"),
      item("x-e", { group: "command" }),
    ];
    // y 不匹配：工具类没有标题行
    expect(outline(buildRows(mixed, ["x-c"], "x", "all", 2))).toEqual([
      "#script:1",
      "x-c",
      "x-a",
      "#command:0",
      "x-e",
      "#settings:0",
      "x-b",
    ]);
  });

  it("只看某一类：只有条目行、不截，照样按搜索词筛", () => {
    expect(outline(buildRows(pool, [], "", "script", 2))).toEqual([
      "s1",
      "s2",
      "s3",
      "s4",
      "s5",
      "s6",
      "s7",
    ]);
    const mixed = [
      item("x-a", { pinned: true }),
      item("x-b"),
      item("y", { group: "tool" }),
      item("x-c"),
    ];
    expect(outline(buildRows(mixed, [], "x", "script", 1))).toEqual(["x-a", "x-b", "x-c"]);
    expect(outline(buildRows(mixed, [], "y", "script", 1))).toEqual([]);
  });

  it("没有条目就没有行", () => {
    expect(buildRows([], [], "", "all", 5)).toEqual([]);
  });
});

describe("keptIndex", () => {
  const all = buildRows(pool, [], "", "all", 5);
  const scripts = buildRows(pool, [], "", "script", 5);
  const at = (rows: LauncherRow[], id: string) => rows.findIndex((row) => row.id === id);

  it("搜索词变了从第一条选起：标题行不算", () => {
    expect(keptIndex(all, at(all, "s3"), all, true)).toBe(1);
    expect(keptIndex(scripts, 3, scripts, true)).toBe(0);
  });

  it("原来选中的还在就留着", () => {
    expect(keptIndex(all, at(all, "s1"), scripts, false)).toBe(0);
    expect(keptIndex(scripts, at(scripts, "s2"), all, false)).toBe(at(all, "s2"));
  });

  it("点「查看全部」时指定的落点还在，就落在它上面；不在了照其余规则走", () => {
    expect(keptIndex(all, at(all, "s1"), scripts, false, "s6")).toBe(at(scripts, "s6"));
    expect(keptIndex(all, at(all, "s1"), scripts, false, "gone")).toBe(0);
  });

  it("选中的条目被收进标题行了，落到它那一类露出的最后一条", () => {
    // 脚本视图里选的是第 6 条，回到「全部」它就被收起来了
    expect(keptIndex(scripts, at(scripts, "s6"), all, false)).toBe(at(all, "s5"));
  });

  it("原来选中的不在新列表里，又没有可落的：从第一条选起", () => {
    // 去了别的类型
    expect(keptIndex(scripts, 0, buildRows(pool, [], "", "tool", 5), false)).toBe(0);
    // 条目没了，这一类也没有收起的
    const trimmed = buildRows(
      pool.filter((entry) => entry.id !== "s7"),
      [],
      "",
      "all",
      7,
    );
    expect(keptIndex(scripts, at(scripts, "s7"), trimmed, false)).toBe(1);
  });

  it("没有条目返回 -1", () => {
    expect(keptIndex(all, 1, [], false)).toBe(-1);
    expect(keptIndex([], 0, [], false)).toBe(-1);
  });
});

describe("parseGroupLimit", () => {
  it("非负整数照用，0 表示不限；其余按默认值", () => {
    expect(parseGroupLimit("0")).toBe(0);
    expect(parseGroupLimit("8")).toBe(8);
    for (const raw of ["", "abc", "-1", "2.5", " "]) {
      expect(parseGroupLimit(raw)).toBe(DEFAULT_GROUP_LIMIT);
    }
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
