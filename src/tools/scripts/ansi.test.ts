import { describe, expect, it } from "vitest";

import { ansiColor256, stripAnsi, styledLines } from "@/tools/scripts/ansi";

/** 每行的 [文本, 样式] 对，方便断言 */
function rows(text: string): [string, string | undefined][][] {
  return styledLines(text).map((spans) => spans.map((span) => [span.text, span.css]));
}

describe("styledLines", () => {
  it("没有转义序列的输出按行切开，片段不带样式", () => {
    expect(rows("hello\nworld\n")).toEqual([[["hello", undefined]], [["world", undefined]]]);
  });

  it("空输出没有行；末尾没换行的最后一行也保留", () => {
    expect(styledLines("")).toEqual([]);
    expect(rows("a\nb")).toEqual([[["a", undefined]], [["b", undefined]]]);
  });

  it("SGR 颜色与属性解成样式，reset 之后回到无样式", () => {
    const out = rows("\u001b[1;31mred\u001b[0m plain");
    expect(out).toEqual([
      [
        ["red", "color:var(--ansi-red);font-weight:700"],
        [" plain", undefined],
      ],
    ]);
  });

  it("属性跨行延续，直到 reset", () => {
    const out = rows("\u001b[32ma\nb\n\u001b[0mc");
    const green = "color:var(--ansi-green)";
    expect(out).toEqual([[["a", green]], [["b", green]], [["c", undefined]]]);
  });

  it("亮色、背景色、斜体、下划线、删除线、反显", () => {
    expect(rows("\u001b[91mx")[0][0][1]).toBe("color:var(--ansi-bright-red)");
    expect(rows("\u001b[44mx")[0][0][1]).toBe("background:var(--ansi-blue)");
    expect(rows("\u001b[3;4;9mx")[0][0][1]).toBe(
      "font-style:italic;text-decoration:underline;text-decoration:line-through",
    );
    expect(rows("\u001b[7mx")[0][0][1]).toBe("color:var(--paper);background:var(--text)");
    expect(rows("\u001b[31;7mx")[0][0][1]).toBe("color:var(--paper);background:var(--ansi-red)");
  });

  it("单独取消某个属性", () => {
    expect(rows("\u001b[1;4mx\u001b[24my")[0]).toEqual([
      ["x", "font-weight:700;text-decoration:underline"],
      ["y", "font-weight:700"],
    ]);
    expect(rows("\u001b[4:3mx")[0][0][1]).toBe("text-decoration:underline");
    expect(rows("\u001b[4:0mx")[0][0][1]).toBeUndefined();
  });

  it("扩展色：256 色与真彩", () => {
    expect(rows("\u001b[38;5;196mx")[0][0][1]).toBe("color:rgb(255, 0, 0)");
    expect(rows("\u001b[38;5;9mx")[0][0][1]).toBe("color:var(--ansi-bright-red)");
    expect(rows("\u001b[38;5;250mx")[0][0][1]).toBe("color:rgb(188, 188, 188)");
    expect(rows("\u001b[105mx")[0][0][1]).toBe("background:var(--ansi-bright-magenta)");
    expect(rows("\u001b[38:5:118mx")[0][0][1]).toBe("color:rgb(135, 255, 0)");
    expect(rows("\u001b[48;2;12;34;56mx")[0][0][1]).toBe("background:rgb(12, 34, 56)");
    expect(rows("\u001b[38:2:12:34:56mx")[0][0][1]).toBe("color:rgb(12, 34, 56)");
    // 扩展色后面的属性照常解析
    expect(rows("\u001b[38;2;1;2;3;1mx")[0][0][1]).toBe("color:rgb(1, 2, 3);font-weight:700");
  });

  it("超范围或残缺的颜色参数退回缺省色，不抛错", () => {
    expect(rows("\u001b[38;5;999mx")[0][0]).toEqual(["x", undefined]);
    expect(rows("\u001b[38;5mx")[0][0]).toEqual(["x", undefined]);
    expect(rows("\u001b[38;2;1;2mx")[0][0]).toEqual(["x", undefined]);
    expect(ansiColor256(1.5)).toBeUndefined();
  });

  it("光标移动、清行、OSC 链接与两字节序列直接丢掉", () => {
    expect(stripAnsi("a\u001b[2Kb")).toBe("ab");
    expect(stripAnsi("\u001b]8;;https://x\u001b\\link\u001b]8;;\u001b\\!")).toBe("link!");
    expect(stripAnsi("\u001b]0;title\u0007ok")).toBe("ok");
    expect(stripAnsi("\u001b(B\u001b7\u001b(Hz")).toBe("z");
    expect(stripAnsi("x\u0007y")).toBe("xy");
  });

  it("流尾残缺的序列先吞掉，坏掉的序列不吞后面的输出", () => {
    const texts = (text: string) => styledLines(text).map((spans) => spans[0].text);
    expect(texts("abc\u001b[3")).toEqual(["abc"]);
    expect(texts("abc\u001b")).toEqual(["abc"]);
    expect(texts("abc\u001b]8;;x")).toEqual(["abc"]);
    // 没有终结符的 CSI：只丢引入符，后面的输出照常显示
    expect(stripAnsi("a\u001b[31\nb")).toBe("a31\nb");
    expect(stripAnsi(`a\u001b[${"1".repeat(5000)}mb`).endsWith("mb")).toBe(true);
  });

  it("孤立的回车按覆盖处理：当前行清掉重写，进度条只留最后一帧", () => {
    expect(rows("10%\r50%\rdone\nnext\n")).toEqual([[["done", undefined]], [["next", undefined]]]);
    expect(rows("\u001b[31m10%\r\u001b[32mdone")[0]).toEqual([["done", "color:var(--ansi-green)"]]);
    expect(rows("a\r\nb")).toEqual([[["a", undefined]], [["b", undefined]]]);
  });

  it("stripAnsi 与渲染出来的文字一致", () => {
    const text =
      "\u001b[1;31mERR\u001b[0m line\u001b[2K\r\u001b[32mok\u001b[0m\n\ttab\u001b]8;;u\u0007";
    expect(stripAnsi(text)).toBe("ok\n\ttab");
  });
});
