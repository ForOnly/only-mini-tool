import { describe, expect, it } from "vitest";

import { paramRef } from "@/tools/scripts/paramRef";

describe("paramRef", () => {
  it("每种带参数模块的语言给出模块里的取值写法", () => {
    const cases: [LanguageKind, string][] = [
      ["python", "params.limit"],
      ["powershell", "$params.limit"],
      ["javascript", "params.limit"],
      ["lua", "params.limit"],
      ["shell", "${params[limit]}"],
      ["ruby", "PARAMS[:limit]"],
      ["php", '$params["limit"]'],
      ["perl", "$params->{limit}"],
      ["r", "params$limit"],
    ];
    for (const [kind, expected] of cases) expect(paramRef(kind, { key: "limit" })).toBe(expected);
  });

  it("批处理走环境变量：key 大写、带设置里的前缀", () => {
    expect(paramRef("batch", { key: "limit" })).toBe("%PARAM_LIMIT%");
    expect(paramRef("batch", { key: "limit" }, "X_")).toBe("%X_LIMIT%");
  });

  it("没有参数模块的语言给不了；key 两端的空白不算", () => {
    expect(paramRef("none", { key: "limit" })).toBeNull();
    expect(paramRef("python", { key: "  limit " })).toBe("params.limit");
  });
});

type LanguageKind = Parameters<typeof paramRef>[0];
