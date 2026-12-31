import { describe, expect, it } from "vitest";
import { createI18n } from "vue-i18n";
import zh from "@/i18n/zh-CN";
import en from "@/i18n/en";
import { settingsIndex, filterSettings, SETTINGS_SECTIONS } from "./sections";

describe("设置索引", () => {
  const { global } = createI18n({ legacy: false, locale: "zh", messages: { zh, en } });
  const index = settingsIndex(global.t);
  it("空查询保留所有分区及顺序", () => {
    expect(filterSettings(index, "  ").map((s) => s.id)).toEqual(
      SETTINGS_SECTIONS.map((s) => s.id),
    );
  });
  it.each([
    ["深色", "theme"],
    ["动效 外观", "motion"],
    ["开机自启", "autostartEnable"],
    ["开机自启 托盘", "autostartEnable"],
    ["系统通知", "notifyAll"],
    ["快捷键 截图", "hotkeyScreenshot"],
  ])("%s 只展示命中的控件", (query, field) => {
    expect(filterSettings(index, query).map((s) => s.fields)).toEqual([[field]]);
  });
  it("跨多个选项的组合词保留共同分区", () => {
    expect(filterSettings(index, "开机自启 系统通知")).toEqual([
      { id: "general", title: "通用", fields: undefined },
    ]);
  });
  it("无匹配时不显示其他分区", () => {
    expect(filterSettings(index, "托盘 截图")).toEqual([]);
  });
  it("中英文都能通过真实控件名称检索", () => {
    for (const locale of ["zh", "en"] as const) {
      global.locale.value = locale;
      const translated = settingsIndex(global.t);
      for (const section of SETTINGS_SECTIONS) {
        for (const field of section.fields) {
          const label = global.t(`settings.${field}`);
          const result = filterSettings(translated, label).find((item) => item.id === section.id);
          expect(result?.fields).toContain(field);
        }
      }
    }
  });
});
