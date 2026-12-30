/** 终端转义序列 → 日志区能渲染的东西。脚本输出走管道，脚本或它用的库一旦带了颜色、进度条，
 *  原样显示就是满屏 `ESC[31m`：这里把 SGR 解成带样式的片段，其余控制序列（光标移动、清屏、
 *  OSC 之类）直接丢掉。只做终端里常见的子集，不追求完整仿真。 */

export interface AnsiSpan {
  text: string;
  /** 内联样式（CSS 文本）；没有属性的片段不带，按纯文本渲染 */
  css?: string;
}

interface Attrs {
  bold: boolean;
  dim: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  inverse: boolean;
  /** SGR 的颜色参数：[31]、[38, 5, 196]、[38, 2, 255, 0, 0]；null = 缺省 */
  fg: number[] | null;
  bg: number[] | null;
}

const ESC = "\u001b";
const BEL = "\u0007";
/** 一个控制序列最多扫这么远：还没有终结符就当它坏了，只丢 ESC 本身，别把后面的输出全吞了 */
const MAX_SEQUENCE_CHARS = 4096;

/** 16 个基本色的名字与 xterm 主题的键名一致；宿主按明暗主题提供同名的 --ansi-* 变量 */
const ANSI_NAMES = [
  "black",
  "red",
  "green",
  "yellow",
  "blue",
  "magenta",
  "cyan",
  "white",
  "bright-black",
  "bright-red",
  "bright-green",
  "bright-yellow",
  "bright-blue",
  "bright-magenta",
  "bright-cyan",
  "bright-white",
];

/** 256 色的第 n 个：0–15 走主题变量，其余是 xterm 的固定色 */
export function ansiColor256(n: number): string | undefined {
  if (!Number.isInteger(n) || n < 0 || n > 255) return undefined;
  if (n < 16) return `var(--ansi-${ANSI_NAMES[n]})`;
  if (n >= 232) {
    const v = 8 + (n - 232) * 10;
    return `rgb(${v}, ${v}, ${v})`;
  }
  const i = n - 16;
  const level = (v: number) => (v === 0 ? 0 : 55 + v * 40);
  return `rgb(${level(Math.floor(i / 36))}, ${level(Math.floor(i / 6) % 6)}, ${level(i % 6)})`;
}

function colorOf(params: number[] | null): string | undefined {
  if (!params) return undefined;
  const [mode, a, b, c, d] = params;
  if (mode >= 30 && mode <= 37) return ansiColor256(mode - 30);
  if (mode >= 40 && mode <= 47) return ansiColor256(mode - 40);
  if (mode >= 90 && mode <= 97) return ansiColor256(mode - 90 + 8);
  if (mode >= 100 && mode <= 107) return ansiColor256(mode - 100 + 8);
  if (mode === 38 || mode === 48) {
    if (a === 5) return ansiColor256(b);
    if (a === 2 && [b, c, d].every((v) => Number.isInteger(v) && v >= 0 && v <= 255)) {
      return `rgb(${b}, ${c}, ${d})`;
    }
  }
  return undefined;
}

function cssOf(attrs: Attrs): string | undefined {
  const color = colorOf(attrs.fg);
  const background = colorOf(attrs.bg);
  const decl: string[] = [];
  if (attrs.inverse) {
    decl.push(`color:${background ?? "var(--paper)"}`, `background:${color ?? "var(--text)"}`);
  } else {
    if (color) decl.push(`color:${color}`);
    if (background) decl.push(`background:${background}`);
  }
  if (attrs.bold) decl.push("font-weight:700");
  if (attrs.dim) decl.push("opacity:0.6");
  if (attrs.italic) decl.push("font-style:italic");
  if (attrs.underline) decl.push("text-decoration:underline");
  if (attrs.strike) decl.push("text-decoration:line-through");
  return decl.length ? decl.join(";") : undefined;
}

function defaultAttrs(): Attrs {
  return {
    bold: false,
    dim: false,
    italic: false,
    underline: false,
    strike: false,
    inverse: false,
    fg: null,
    bg: null,
  };
}

/** 扩展色（38;5;n、38;2;r;g;b，冒号写法 38:5:n、38:2:r:g:b 也在同一个 token 里）：返回颜色参数和下一个 token 的下标 */
function extendedColor(
  code: number,
  tokens: string[],
  index: number,
  parts: string[],
): { params: number[] | null; next: number } {
  if (parts.length > 1) {
    if (parts[1] === "5") return { params: [code, 5, Number(parts[2])], next: index + 1 };
    if (parts[1] === "2") {
      return { params: [code, 2, ...parts.slice(-3).map(Number)], next: index + 1 };
    }
  }
  if (tokens[index + 1] === "5") {
    return { params: [code, 5, Number(tokens[index + 2])], next: index + 3 };
  }
  if (tokens[index + 1] === "2") {
    const rgb = tokens.slice(index + 2, index + 5).map(Number);
    return { params: [code, 2, ...rgb], next: index + 5 };
  }
  return { params: null, next: index + 1 };
}

function applySgr(attrs: Attrs, params: string) {
  const tokens = params === "" ? [""] : params.split(";");
  for (let k = 0; k < tokens.length; k++) {
    const parts = tokens[k].split(":");
    const code = Number(parts[0] || "0");
    if (!Number.isInteger(code)) continue;
    switch (code) {
      case 0:
        Object.assign(attrs, defaultAttrs());
        break;
      case 1:
        attrs.bold = true;
        break;
      case 2:
        attrs.dim = true;
        break;
      case 3:
        attrs.italic = true;
        break;
      // 4:0 是「取消下划线」的冒号写法
      case 4:
        attrs.underline = parts[1] !== "0";
        break;
      case 7:
        attrs.inverse = true;
        break;
      case 9:
        attrs.strike = true;
        break;
      case 21:
      case 22:
        attrs.bold = false;
        attrs.dim = false;
        break;
      case 23:
        attrs.italic = false;
        break;
      case 24:
        attrs.underline = false;
        break;
      case 27:
        attrs.inverse = false;
        break;
      case 29:
        attrs.strike = false;
        break;
      case 38:
      case 48: {
        const { params: color, next } = extendedColor(code, tokens, k, parts);
        if (color) attrs[code === 38 ? "fg" : "bg"] = color;
        k = next - 1;
        break;
      }
      case 39:
        attrs.fg = null;
        break;
      case 49:
        attrs.bg = null;
        break;
      default:
        if (code >= 30 && code <= 37) attrs.fg = [code];
        else if (code >= 40 && code <= 47) attrs.bg = [code];
        else if (code >= 90 && code <= 97) attrs.fg = [code];
        else if (code >= 100 && code <= 107) attrs.bg = [code];
    }
  }
}

/** 从 i 处的 ESC 起找控制序列的结尾（下一个字符的下标）；流尾还不完整的返回 -1 */
function sequenceEnd(text: string, i: number): number {
  const next = text[i + 1];
  if (next === undefined) return -1;
  const limit = Math.min(text.length, i + 2 + MAX_SEQUENCE_CHARS);
  if (next === "[") {
    let j = i + 2;
    while (j < limit && text.charCodeAt(j) >= 0x20 && text.charCodeAt(j) < 0x40) j++;
    if (j >= text.length) return -1;
    const final = text.charCodeAt(j);
    return j >= limit || final < 0x40 || final > 0x7e ? i + 2 : j + 1;
  }
  if (next === "]") {
    let j = i + 2;
    while (j < limit && text[j] !== BEL && !(text[j] === ESC && text[j + 1] === "\\")) j++;
    if (j >= text.length) return -1;
    if (text[j] === BEL) return j + 1;
    if (text[j] === ESC) return j + 2;
    return i + 2;
  }
  // 字符集切换之类是三个字符，其余两字节序列（RIS、DECSC…）两个
  return "()*+#%".includes(next) ? i + 3 : i + 2;
}

/** 把 xterm 主题键名的 16 色色板（terminalTheme.ansiPalette）变成 --ansi-* 变量声明，挂在日志区根元素上 */
export function ansiCssVars(palette: Record<string, string>): string {
  return Object.entries(palette)
    .map(
      ([name, value]) => `--ansi-${name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}: ${value}`,
    )
    .join(";");
}

/** 一段输出切成行，每行是带样式的片段。SGR 属性跨行延续；`\r\n` 是换行，孤立的 `\r` 按终端的回车覆盖
 *  处理——当前行清掉重写，进度条只留最后一帧。流尾残缺的序列先吞掉，后续输出到了整段重新解析。 */
export function styledLines(text: string): AnsiSpan[][] {
  if (!text) return [];
  const attrs = defaultAttrs();
  const lines: AnsiSpan[][] = [];
  let spans: AnsiSpan[] = [];
  let run = "";
  let css: string | undefined;
  const flush = () => {
    if (run) spans.push(css ? { text: run, css } : { text: run });
    run = "";
  };
  for (let i = 0; i < text.length;) {
    const ch = text[i];
    if (ch === ESC) {
      const end = sequenceEnd(text, i);
      if (end < 0) break;
      if (text[i + 1] === "[" && text[end - 1] === "m") {
        applySgr(attrs, text.slice(i + 2, end - 1));
        flush();
        css = cssOf(attrs);
      }
      i = end;
    } else if (ch === "\n") {
      flush();
      lines.push(spans);
      spans = [];
      i++;
    } else if (ch === "\r") {
      if (text[i + 1] === "\n") {
        i++;
        continue;
      }
      run = "";
      spans = [];
      i++;
    } else if (ch === "\t" || ch >= " ") {
      run += ch;
      i++;
    } else {
      // BEL、NUL 之类剩下的 C0 控制字符
      i++;
    }
  }
  if (run || spans.length) {
    flush();
    lines.push(spans);
  }
  return lines;
}

/** 去掉控制序列后的纯文本（复制、另存用）。行结构照旧，孤立 `\r` 的覆盖已经算在里面 */
export function stripAnsi(text: string): string {
  return styledLines(text)
    .map((spans) => spans.map((span) => span.text).join(""))
    .join("\n");
}
