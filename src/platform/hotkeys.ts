/** 全局快捷键。写法与规范形式由后端 `domain::hotkey` 校验，这里只负责登记与注销。 */

export {
  isRegistered,
  register as registerHotkey,
  unregister as unregisterHotkey,
  unregisterAll as unregisterAllHotkeys,
} from "@tauri-apps/plugin-global-shortcut";

/** 给人看时修饰键的顺序 */
const MODIFIERS = ["control", "alt", "shift", "super"] as const;

/** 规范写法（`shift+control+alt+KeyK`）转成给人看的；修饰键固定按 Ctrl、Alt、Shift、Win 排 */
export function hotkeyLabel(canonical: string): string {
  const tokens = canonical.split("+");
  const label = (token: string): string =>
    KEY_LABELS[token] ?? (/^Key[A-Z]$/.test(token) ? token.slice(3) : token);
  return [
    ...MODIFIERS.filter((modifier) => tokens.includes(modifier)),
    ...tokens.filter((token) => !(MODIFIERS as readonly string[]).includes(token)),
  ]
    .map(label)
    .join(" + ");
}

const KEY_LABELS: Record<string, string> = {
  control: "Ctrl",
  alt: "Alt",
  shift: "Shift",
  super: "Win",
  Space: "Space",
  Digit0: "0",
  Digit1: "1",
  Digit2: "2",
  Digit3: "3",
  Digit4: "4",
  Digit5: "5",
  Digit6: "6",
  Digit7: "7",
  Digit8: "8",
  Digit9: "9",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Minus: "-",
  Equal: "=",
  Backquote: "`",
};

/** 键盘事件转成规范写法：修饰键在前（顺序与后端的规范形式一致：shift、control、alt、super），主键在后，
 *  如 `control+alt+KeyK`。存下去前由后端校验。单独按修饰键不算一组，返回 null。 */
export function hotkeyFromEvent(event: KeyboardEvent): string | null {
  const key = mainKey(event);
  if (!key) return null;
  const parts: string[] = [];
  if (event.shiftKey) parts.push("shift");
  if (event.ctrlKey) parts.push("control");
  if (event.altKey) parts.push("alt");
  if (event.metaKey) parts.push("super");
  parts.push(key);
  return parts.join("+");
}

/** 主键的写法：字母、数字用 `KeyA` / `Digit1`，其余用 `Code` 的名字（Space、F1、ArrowUp…） */
function mainKey(event: KeyboardEvent): string | null {
  if (/^(Control|Alt|Shift|Meta|OS|AltGraph|Unidentified|Dead)$/.test(event.key)) return null;
  if (/^[a-zA-Z]$/.test(event.key)) return `Key${event.key.toUpperCase()}`;
  if (/^[0-9]$/.test(event.key)) return `Digit${event.key}`;
  return event.code || null;
}
