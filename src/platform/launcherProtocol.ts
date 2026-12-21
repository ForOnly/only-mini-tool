import type { LauncherCommand } from "@/api/types";

/** 启动器里的条目分组，也是显示顺序：运行中的 → 脚本 → 工具 → 命令 → 设置 */
export type LauncherGroup = "running" | "script" | "tool" | "command" | "settings";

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

/** 「最近选中」的条目排在同组前面，记在本机 */
export const LAUNCHER_RECENT_KEY = "launcher.recent";
export const LAUNCHER_RECENT_LIMIT = 5;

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

/** 有搜索词时，固定的和最近选中的排前（组间顺序作次级排序）；没有搜索词就按组顺序原样显示 */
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
