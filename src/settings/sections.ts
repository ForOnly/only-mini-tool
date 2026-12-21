/** 系统设置的分区，按设置页里的顺序。托盘菜单、启动器与通知按 id 跳到对应那一段。 */
export type SettingsSection = "appearance" | "general" | "hotkeys" | "language" | "debug" | "about";

export const SETTINGS_SECTIONS: { id: SettingsSection; labelKey: string }[] = [
  { id: "appearance", labelKey: "settings.section.appearance" },
  { id: "general", labelKey: "settings.section.general" },
  { id: "hotkeys", labelKey: "settings.section.hotkeys" },
  { id: "language", labelKey: "settings.section.language" },
  { id: "debug", labelKey: "settings.section.debug" },
  { id: "about", labelKey: "settings.section.about" },
];

export function isSettingsSection(value: string | null | undefined): value is SettingsSection {
  return SETTINGS_SECTIONS.some((section) => section.id === value);
}
