import { describe, expect, it } from "vitest";

import { duplicateEnvKeys, mergeEnvRows, reportedEnvRows, type EnvRow } from "./envRows";

function row(key: string, value = ""): EnvRow {
  return { key, value };
}

function keys(rows: EnvRow[]): string[] {
  return rows.map((r) => r.key);
}

describe("环境变量行规则", () => {
  it("空键行和重复键行不对外报出", () => {
    const rows = [row("A", "1"), row("", "x"), row("PATH", "a"), row("PATH", "b"), row("B", "2")];
    expect(reportedEnvRows(rows)).toEqual([row("A", "1"), row("PATH", "a"), row("B", "2")]);
  });

  it("键不分大小写：Path 与 PATH 算重复，只报第一条", () => {
    const rows = [row("Path", "a"), row("PATH", "b")];
    expect(reportedEnvRows(rows)).toEqual([row("Path", "a")]);
    expect(duplicateEnvKeys(rows)).toEqual(["PATH"]);
  });

  it("没有重复时不报", () => {
    expect(duplicateEnvKeys([row("A"), row(""), row("B")])).toEqual([]);
  });

  it("清空中间一行的键：这一行原位保留，后面的行不上移", () => {
    const current = [row("A", "1"), row("", "2"), row("C", "3")];
    const incoming = [row("A", "1"), row("C", "3")];
    expect(mergeEnvRows(current, incoming)).toEqual(current);
  });

  it("重复键的行在回环后原位保留", () => {
    const current = [row("PATH", "a"), row("X", "1"), row("PATH", "b")];
    const incoming = [row("PATH", "a"), row("X", "1")];
    expect(mergeEnvRows(current, incoming)).toEqual(current);
  });

  it("父组件多出的行接在后面", () => {
    const current = [row("A", "1")];
    const incoming = [row("A", "1"), row("B", "2")];
    expect(mergeEnvRows(current, incoming)).toEqual([row("A", "1"), row("B", "2")]);
  });

  it("父组件已经没有的行跟着去掉", () => {
    const current = [row("A", "1"), row("B", "2"), row("C", "3")];
    const incoming = [row("A", "1"), row("C", "3")];
    expect(mergeEnvRows(current, incoming)).toEqual([row("A", "1"), row("C", "3")]);
  });

  it("外部整体替换：换内容，本地行留着", () => {
    const current = [row("A", "1"), row("", "draft")];
    const incoming = [row("X", "x"), row("Y", "y")];
    const merged = mergeEnvRows(current, incoming);
    expect(keys(merged)).toEqual(["X", "", "Y"]);
    expect(merged[1]).toEqual(row("", "draft"));
  });

  it("认键不认位置：父组件重排或去了空白，行位置不变", () => {
    const current = [row(" 1", "one"), row("A", "a")];
    // 对象里整数样式的键排在前面
    const incoming = [row("A", "a"), row("1", "one")];
    const merged = mergeEnvRows(current, incoming);
    expect(keys(merged)).toEqual(["1", "A"]);
    expect(merged[0]).toEqual(row("1", "one"));
  });
});
