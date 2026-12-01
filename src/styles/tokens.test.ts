import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";

// 样式 token 的单一来源：tokens.css。--font-mono 曾被使用却从未定义（实际走的是调用方的回退栈）
const SRC = join(process.cwd(), "src");
const TOKENS = readFileSync(join(SRC, "styles/tokens.css"), "utf8");

function walk(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (name !== "generated") walk(path, out);
    } else if (/\.(vue|css)$/.test(name)) {
      out.push(path);
    }
  }
  return out;
}

const defined = new Set([...TOKENS.matchAll(/(--[a-z0-9-]+)\s*:/gi)].map((m) => m[1]));

describe("样式 token", () => {
  it("用到的 var(--x) 都有定义：在 tokens.css，或由所在文件自己声明", () => {
    const undefined_uses: string[] = [];
    for (const file of walk(SRC)) {
      const source = readFileSync(file, "utf8");
      const local = new Set([...source.matchAll(/(--[a-z0-9-]+)\s*:/gi)].map((m) => m[1]));
      for (const m of source.matchAll(/var\((--[a-z0-9-]+)/gi)) {
        // reka-ui 运行时注入的 CSS 变量（如 --reka-select-trigger-width）
        if (m[1].startsWith("--reka-")) continue;
        if (!defined.has(m[1]) && !local.has(m[1])) {
          undefined_uses.push(`${relative(process.cwd(), file)}: ${m[1]}`);
        }
      }
    }
    expect(undefined_uses).toEqual([]);
  });
});

// WCAG 对比度：正常字号文字 4.5:1。只守住真正用作文字的配对；
// --surface-2 上的瞬时悬停态（高亮的危险菜单项等）按 3:1 的界面元素标准另行对待
function schemeValues(block: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of block.matchAll(/(--[a-z0-9-]+):\s*(#[0-9a-f]{6})/gi)) {
    out[m[1]] = m[2];
  }
  return out;
}

function blockOf(selector: string): string {
  const start = TOKENS.indexOf(`${selector} {`);
  const end = TOKENS.indexOf("}", start);
  return TOKENS.slice(start, end);
}

const base = schemeValues(blockOf(":root"));
const light = { ...base, ...schemeValues(blockOf('html[data-scheme="light"]')) };
const dark = { ...base, ...schemeValues(blockOf('html[data-scheme="dark"]')) };

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(fg: string, bg: string): number {
  const [hi, lo] = [luminance(fg), luminance(bg)].sort((a, b) => b - a);
  return (hi + 0.05) / (lo + 0.05);
}

const TEXT_PAIRS: [fg: string, bg: string][] = [
  ["--text", "--bg"],
  ["--text", "--surface"],
  ["--text-muted", "--bg"],
  ["--text-muted", "--surface"],
  ["--on-accent", "--accent"],
  ["--on-accent", "--danger-solid"],
  ["--accent-text", "--surface"],
  ["--accent-text", "--bg"],
  ["--danger", "--surface"],
];

describe.each([
  ["浅色", light],
  ["深色", dark],
])("%s 配色", (name, values) => {
  it.each(TEXT_PAIRS)("%s 在 %s 上 ≥ 4.5:1", (fg, bg) => {
    expect(contrast(values[fg], values[bg]), `${name}：${fg} 在 ${bg} 上`).toBeGreaterThanOrEqual(
      4.5,
    );
  });
});
