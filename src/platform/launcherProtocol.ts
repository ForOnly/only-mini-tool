import type { LauncherCommand } from "@/api/types";

/** 启动器里的条目分组，也是显示顺序：运行中的 → 脚本 → 工具 → 命令 → 设置。
 *  类型由这张表推出，有搜索词时同一类也按它归拢、不交错；漏了一组，条目的 group 先编不过，
 *  不会到「全部」下才静默消失 */
export const LAUNCHER_GROUPS = ["running", "script", "tool", "command", "settings"] as const;
export type LauncherGroup = (typeof LAUNCHER_GROUPS)[number];

/** 主窗口整份发给启动器窗口的条目。启动器只做筛选和选择，执行交回主窗口。 */
export interface LauncherItem {
  id: string;
  group: LauncherGroup;
  title: string;
  description?: string;
  /** 名称、描述之外参与匹配的词 */
  keywords?: string[];
  pinned?: boolean;
  /** 给人看的快捷键 */
  hotkey?: string;
  /** 已经有它在跑 */
  busy?: boolean;
  command: LauncherCommand;
  /** 次操作（→ 或 Ctrl+回车）：脚本 = 显示主窗口并进入它的运行模式 */
  alt?: LauncherCommand;
}

/** 类型筛选：「全部」，或只看一种。运行中的任务不单独筛：最多 3 条，没有搜索词时列在最前 */
export type LauncherFilter = "all" | "script" | "tool" | "command" | "settings";
export const LAUNCHER_FILTERS: readonly LauncherFilter[] = [
  "all",
  "script",
  "tool",
  "command",
  "settings",
];

/** 列表里的一行：某一类的标题，或者一个条目 */
export type LauncherRow =
  | {
      kind: "header";
      id: string;
      group: LauncherGroup;
      /** 「全部」下这一类收起了几条，0 表示都露着 */
      hidden: number;
      /** 收起的第一条：点「查看全部」后选中落在它上面；没有收起的为 null */
      next: string | null;
    }
  | { kind: "item"; id: string; group: LauncherGroup; item: LauncherItem };

/** 主窗口整份发来的内容：条目，加上「全部」下每种类型默认露几条 */
export interface LauncherContent {
  items: LauncherItem[];
  groupLimit: number;
}

/** 「最近选中」的条目有搜索词时排前，记在本机 */
export const LAUNCHER_RECENT_KEY = "launcher.recent";
export const LAUNCHER_RECENT_LIMIT = 5;

/** 「全部」下每种类型默认露几条（设置 → 通用里改），记在本机；0 表示不限 */
export const LAUNCHER_GROUP_LIMIT_KEY = "launcher.groupLimit";
export const DEFAULT_GROUP_LIMIT = 5;

/** 设置里存的是字符串；不是非负整数就按默认值 */
export function parseGroupLimit(raw: string): number {
  const value = Number(raw);
  return raw.trim() !== "" && Number.isInteger(value) && value >= 0 ? value : DEFAULT_GROUP_LIMIT;
}

/** 读最近选中的条目 id，新的在前 */
export function readRecentItems(): string[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(LAUNCHER_RECENT_KEY) ?? "[]");
    return Array.isArray(parsed)
      ? parsed.filter((item): item is string => typeof item === "string")
      : [];
  } catch {
    return [];
  }
}

export function rememberRecentItem(ids: string[], id: string): string[] {
  return [id, ...ids.filter((item) => item !== id)].slice(0, LAUNCHER_RECENT_LIMIT);
}

export function matchesQuery(item: LauncherItem, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  const haystack = [item.title, item.description ?? "", ...(item.keywords ?? [])]
    .join("\n")
    .toLowerCase();
  // 空格分开的几个词都要出现，顺序不限
  return needle.split(/\s+/).every((word) => haystack.includes(word));
}

/** 有搜索词时，固定的和最近选中的排前，同分的保持原顺序；没有搜索词就原样返回。同类归拢在 buildRows 里做 */
export function rankItems(
  items: LauncherItem[],
  recentIds: string[],
  query: string,
): LauncherItem[] {
  if (!query.trim()) return items;
  const rank = (item: LauncherItem) =>
    (recentIds.indexOf(item.id) === -1 ? 0 : 2) + (item.pinned ? 1 : 0);
  return items
    .filter((item) => matchesQuery(item, query))
    .map((item, index) => ({ item, index, rank: rank(item) }))
    .sort((a, b) => b.rank - a.rank || a.index - b.index)
    .map((entry) => entry.item);
}

/** 算出列表里的行。只看某一类时该类全列（照样按搜索词筛），只有条目行；
 *  「全部」下每一类先出一行标题：运行中的不限额，其余每种取前 `limit` 条 */
export function buildRows(
  items: LauncherItem[],
  recentIds: string[],
  query: string,
  filter: LauncherFilter,
  limit: number,
): LauncherRow[] {
  const ranked = rankItems(
    filter === "all" ? items : items.filter((item) => item.group === filter),
    recentIds,
    query,
  );
  if (filter !== "all") {
    return ranked.map((item): LauncherRow => ({
      kind: "item",
      id: item.id,
      group: item.group,
      item,
    }));
  }
  const rows: LauncherRow[] = [];
  // 按固定的顺序把同一类归拢：不靠主窗口发来的顺序，有搜索词时也不交错
  for (const group of LAUNCHER_GROUPS) {
    const entries = ranked.filter((item) => item.group === group);
    if (!entries.length) continue;
    const cut =
      group === "running" || limit <= 0 ? entries.length : Math.min(limit, entries.length);
    rows.push({
      kind: "header",
      id: `group:${group}`,
      group,
      hidden: entries.length - cut,
      next: entries[cut]?.id ?? null,
    });
    for (const item of entries.slice(0, cut)) {
      rows.push({ kind: "item", id: item.id, group, item });
    }
  }
  return rows;
}

/** 列表变了之后选中落到哪一行。只落在条目行上，没有条目返回 -1：
 *  搜索词变了从第一条选起；`wanted` 还在就落在它上面（点「查看全部」时是它收起的第一条）；
 *  原来选中的还在就留着，被收进标题行的落到它那一类露出的最后一条；都没有才从第一条选起 */
export function keptIndex(
  lastRows: LauncherRow[],
  lastIndex: number,
  rows: LauncherRow[],
  queryChanged: boolean,
  wanted: string | null = null,
): number {
  const first = rows.findIndex((row) => row.kind === "item");
  if (queryChanged) return first;
  if (wanted) {
    const found = rows.findIndex((row) => row.id === wanted);
    if (found !== -1) return found;
  }
  const last = lastRows[lastIndex];
  if (last?.kind !== "item") return first;
  const same = rows.findIndex((row) => row.id === last.id);
  if (same !== -1) return same;
  // 选中的条目被收进标题行了：落到它那一类露出的最后一条
  const header = rows.findIndex(
    (row) => row.kind === "header" && row.group === last.group && row.hidden > 0,
  );
  if (header !== -1) {
    let end = header + 1;
    while (end < rows.length && rows[end].kind === "item") end += 1;
    if (end > header + 1) return end - 1;
  }
  return first;
}
