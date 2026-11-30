import { describe, expect, it } from "vitest";

import type { ScriptDto } from "@/api/types";

import { snapshotKey } from "./useScripts";

function makeDto(overrides: Partial<ScriptDto> = {}): ScriptDto {
  return {
    id: 1n,
    name: "demo",
    description: "",
    language: "python",
    body: "print(1)",
    env: {},
    paramsSchema: [],
    argsTemplate: { before: [], after: [] },
    createdAt: "",
    updatedAt: "",
    ...overrides,
  };
}

describe("snapshotKey", () => {
  it("内容相同的脚本键相同，id 与时间戳不参与", () => {
    const a = makeDto({ id: 1n, updatedAt: "2026-01-01" });
    const b = makeDto({ id: 2n, updatedAt: "2026-12-31" });
    expect(snapshotKey(b)).toBe(snapshotKey(a));
  });

  it("正文、名称、参数定义任一变化都会改变键", () => {
    const base = snapshotKey(makeDto());
    expect(snapshotKey(makeDto({ body: "print(2)" }))).not.toBe(base);
    expect(snapshotKey(makeDto({ name: "renamed" }))).not.toBe(base);
    expect(snapshotKey(makeDto({ description: "d" }))).not.toBe(base);
  });

  it("未设置的 venv 与空串等价", () => {
    expect(snapshotKey(makeDto({ venvName: "" }))).toBe(snapshotKey(makeDto()));
  });
});
