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
  it("系统回退与显式深色使用同一套变量", () => {
    const body = (selector: string) => blockOf(selector).split("{")[1].replace(/\s+/g, " ").trim();
    expect(body(":root:not([data-scheme])")).toBe(body('html[data-scheme="dark"]'));
  });

  it("backdrop-filter 只经 styles/base.css 的 .glass* 工具类使用", () => {
    const violations: string[] = [];
    for (const file of walk(SRC)) {
      const rel = relative(process.cwd(), file).replace(/\\/g, "/");
      if (rel === "src/styles/base.css") continue;
      const source = readFileSync(file, "utf8");
      if (/backdrop-filter\s*:/i.test(source)) {
        violations.push(rel);
      }
    }
    expect(violations).toEqual([]);
  });
});

// 普通字号文字的对比度至少为 4.5:1。
function schemeValues(block: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of block.matchAll(
    /(--[a-z0-9-]+):\s*(#[0-9a-f]{6}(?:[0-9a-f]{2})?)(?![0-9a-f])/gi,
  )) {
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

type Rgba = [r: number, g: number, b: number, a: number];

function parseHex(hex: string): Rgba {
  const r = parseInt(hex.slice(1, 3), 16) / 255;
  const g = parseInt(hex.slice(3, 5), 16) / 255;
  const b = parseInt(hex.slice(5, 7), 16) / 255;
  const a = hex.length === 9 ? parseInt(hex.slice(7, 9), 16) / 255 : 1;
  return [r, g, b, a];
}

function compositeOver(fg: Rgba, bg: Rgba): Rgba {
  const [fr, fg_, fb, fa] = fg;
  const [br, bg_, bb] = bg;
  return [fr * fa + br * (1 - fa), fg_ * fa + bg_ * (1 - fa), fb * fa + bb * (1 - fa), 1];
}

function luminance([r, g, b]: Rgba): number {
  const [rl, gl, bl] = [r, g, b].map((v) =>
    v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * rl + 0.7152 * gl + 0.0722 * bl;
}

function contrast(fg: Rgba, bg: Rgba): number {
  const [hi, lo] = [luminance(fg), luminance(bg)].sort((a, b) => b - a);
  return (hi + 0.05) / (lo + 0.05);
}

const TEXT_PAIRS: [fg: string, bg: string][] = [
  ["--text", "--bg"],
  ["--text", "--surface"],
  ["--text", "--paper"],
  ["--text-muted", "--bg"],
  ["--text-muted", "--surface"],
  ["--text-muted", "--paper"],
  ["--on-accent", "--accent"],
  ["--on-accent", "--accent-hover"],
  ["--on-danger", "--danger-solid"],
  ["--success", "--surface-2"],
  ["--warning", "--surface-2"],
  ["--danger", "--surface-2"],
  ["--accent-text", "--surface-2"],
  ["--text-muted", "--surface-2"],
  ["--accent-text", "--surface"],
  ["--accent-text", "--bg"],
  ["--danger", "--surface"],
];

const GLASS_LAYERS = ["--glass-strong", "--glass", "--glass-soft", "--glass-bar"] as const;
const GLASS_TEXTS = ["--text", "--text-muted", "--accent-text"] as const;

describe.each([
  ["浅色", light],
  ["深色", dark],
])("%s 配色", (name, values) => {
  it.each(TEXT_PAIRS)("%s 在 %s 上 ≥ 4.5:1", (fg, bg) => {
    expect(
      contrast(parseHex(values[fg]), parseHex(values[bg])),
      `${name}：${fg} 在 ${bg} 上`,
    ).toBeGreaterThanOrEqual(4.5);
  });

  // 玻璃最坏情况：把每个流光色斑全强度铺在底色上，再叠半透明玻璃层，守住文字可读性
  const blobs = Object.entries(values)
    .filter(([key]) => key.startsWith("--glass-blob-"))
    .map(([, hex]) => parseHex(hex));
  const canvases = ["--bg", "--glass-bg-start", "--glass-bg-end"]
    .map((k) => values[k])
    .filter(Boolean)
    .map(parseHex);
  const worstBackdrops = canvases.flatMap((canvas) => [
    canvas,
    ...blobs.map((blob) => compositeOver(blob, canvas)),
  ]);

  it.each(GLASS_TEXTS.flatMap((fg) => GLASS_LAYERS.map((layer) => [fg, layer] as const)))(
    "%s 透过 %s 在最坏流光底层上 ≥ 4.5:1",
    (fg, layer) => {
      const fgColor = parseHex(values[fg]);
      const glassColor = parseHex(values[layer]);
      const worst = Math.min(
        ...worstBackdrops.map((bg) => contrast(fgColor, compositeOver(glassColor, bg))),
      );
      expect(worst, `${name}：${fg} 透过 ${layer}`).toBeGreaterThanOrEqual(4.5);
    },
  );
});
