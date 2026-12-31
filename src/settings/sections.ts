import { searchMatcher } from "@/utils/search";

/** 系统设置的分区，按设置页里的顺序。托盘菜单、启动器与通知按 id 跳到对应那一段。 */
export const SETTINGS_SECTIONS = [
  { id: "appearance", fields: ["theme", "motion"] },
  {
    id: "general",
    fields: ["closeBehavior", "autostartEnable", "notifyAll", "launcherLimit", "quitApp"],
  },
  { id: "hotkeys", fields: ["hotkeyLauncher", "hotkeyScreenshot", "hotkeyScripts"] },
  { id: "language", fields: [] },
  { id: "debug", fields: [] },
  { id: "about", fields: [] },
] as const;

export type SettingsSection = (typeof SETTINGS_SECTIONS)[number]["id"];
export type SettingField = (typeof SETTINGS_SECTIONS)[number]["fields"][number];

export function settingsIndex(t: (key: string) => string) {
  return SETTINGS_SECTIONS.map(({ id, fields }) => {
    const entries = fields.map((field) => ({
      field,
      text: [t(`settings.${field}`), t(`settings.keywords.${field}`)].join(" "),
    }));
    const shared = [t("settings.title"), t(`settings.keywords.${id}`)];
    return {
      id,
      title: t(`settings.section.${id}`),
      entries,
      shared,
      keywords: [...shared, ...entries.map((item) => item.text)],
    };
  });
}

export function filterSettings(index: ReturnType<typeof settingsIndex>, query: string) {
  if (!query.trim()) return index.map(({ id, title }) => ({ id, title, fields: undefined }));
  const matches = searchMatcher(query);
  return index.filter(matches).map(({ id, title, shared, entries }) => {
    const fields = entries
      .filter(({ text }) => matches({ title, keywords: [...shared, text] }))
      .map((item) => item.field);
    // 组合词可能跨多个控件，此时保留整个分区。
    return { id, title, fields: fields.length ? fields : undefined };
  });
}

export function isSettingsSection(value: string | null | undefined): value is SettingsSection {
  return SETTINGS_SECTIONS.some((section) => section.id === value);
}
