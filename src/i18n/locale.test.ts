import { describe, expect, it } from "vitest";

import { resolveLocale } from "./locale";

describe("resolveLocale", () => {
  it("跟随系统时中文一律用简体中文，其余用英文", () => {
    expect(resolveLocale("system", "zh-CN")).toBe("zh-CN");
    expect(resolveLocale("system", "zh-Hans-CN")).toBe("zh-CN");
    expect(resolveLocale("system", "ZH-TW")).toBe("zh-CN");
    expect(resolveLocale("system", "en-US")).toBe("en");
    expect(resolveLocale("system", "ja")).toBe("en");
    expect(resolveLocale("system", "")).toBe("en");
  });

  it("选了就按选的来，不看系统", () => {
    expect(resolveLocale("en", "zh-CN")).toBe("en");
    expect(resolveLocale("zh-CN", "en-US")).toBe("zh-CN");
  });
});
