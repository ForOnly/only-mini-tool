import { describe, expect, it } from "vitest";

import { timeoutInputText, timeoutMsFromInput } from "./timeout";

describe("timeout", () => {
  it("秒转毫秒，留空是没设", () => {
    expect(timeoutMsFromInput("")).toBeUndefined();
    expect(timeoutMsFromInput("  ")).toBeUndefined();
    expect(timeoutMsFromInput("30")).toBe(30_000);
    expect(timeoutMsFromInput(" 90 ")).toBe(90_000);
  });

  it("超出范围的值原样交给后端去拒，不在前端悄悄改掉", () => {
    expect(timeoutMsFromInput("0")).toBe(0);
    expect(timeoutMsFromInput("-5")).toBe(-5_000);
    expect(timeoutMsFromInput("99999999")).toBe(99_999_999_000);
  });

  it("毫秒转输入框文字", () => {
    expect(timeoutInputText(undefined)).toBe("");
    expect(timeoutInputText(null)).toBe("");
    expect(timeoutInputText(300_000)).toBe("300");
    expect(timeoutInputText(1_500)).toBe("1.5");
  });
});
