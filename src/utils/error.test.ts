import { describe, expect, it } from "vitest";

import { errorI18nKey, formatAppError, getErrorCode } from "./error";

// 模拟 vue-i18n：有文案返回文案（带 {detail} 的做插值），没有则原样返回键
const translate = (key: string, params?: Record<string, unknown>) =>
  key === "errors.ocr.timeout"
    ? "识别超时"
    : key === "errors.scripts.name_exists"
      ? `名称「${params?.detail}」已被使用`
      : key;

describe("formatAppError", () => {
  it("错误码有对应文案时显示文案", () => {
    expect(formatAppError({ code: "ocr.timeout", message: "raw detail" }, translate)).toBe(
      "识别超时",
    );
  });

  it("带码错误把后端原文作为 detail 插进文案", () => {
    expect(formatAppError({ code: "scripts.name_exists", message: "demo" }, translate)).toBe(
      "名称「demo」已被使用",
    );
    // 没有 message 也不留占位符
    expect(formatAppError({ code: "scripts.name_exists" }, translate)).toBe("名称「」已被使用");
  });

  it("错误码没有对应文案时回退到后端原文", () => {
    expect(
      formatAppError({ code: "validation_error", message: "invalid timeout" }, translate),
    ).toBe("invalid timeout");
  });

  it("不传翻译函数时显示后端原文", () => {
    expect(formatAppError({ code: "ocr.timeout", message: "raw detail" })).toBe("raw detail");
  });

  it("字符串错误原样显示，其余显示兜底文案", () => {
    expect(formatAppError("boom")).toBe("boom");
    expect(formatAppError(undefined)).toBe("Unknown error");
  });
});

describe("getErrorCode", () => {
  it("只接受对象上的字符串 code", () => {
    expect(getErrorCode({ code: "ocr.timeout" })).toBe("ocr.timeout");
    expect(getErrorCode({ code: 42 })).toBeNull();
    expect(getErrorCode("ocr.timeout")).toBeNull();
    expect(getErrorCode(null)).toBeNull();
  });

  it("错误码映射为 i18n 键", () => {
    expect(errorI18nKey("ocr.timeout")).toBe("errors.ocr.timeout");
  });
});
