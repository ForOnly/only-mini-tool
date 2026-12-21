import { describe, expect, it } from "vitest";

import { joinArgs } from "./runtimeArgs";

describe("joinArgs", () => {
  it("普通参数用空格连起来", () => {
    expect(joinArgs([])).toBe("");
    expect(joinArgs(["-NoProfile", "-File"])).toBe("-NoProfile -File");
  });

  it("带空白或空串的参数加引号，与后端的拆分规则互逆", () => {
    expect(joinArgs(["-x", "a b", "c"])).toBe('-x "a b" c');
    expect(joinArgs(["a", "", "b"])).toBe('a "" b');
    // 单独的空引号紧挨着别的字符会被当成拼接，所以空参数两边必须有分隔
    expect(joinArgs(["", "x"])).toBe('"" x');
  });
});
