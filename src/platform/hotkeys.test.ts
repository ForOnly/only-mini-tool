import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/plugin-global-shortcut", () => ({
  isRegistered: vi.fn(),
  register: vi.fn(),
  unregister: vi.fn(),
  unregisterAll: vi.fn(),
}));

const { hotkeyFromEvent, hotkeyLabel } = await import("./hotkeys");

function key(
  value: string,
  code: string,
  mods: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {},
): KeyboardEvent {
  return {
    key: value,
    code,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    metaKey: false,
    ...mods,
  } as KeyboardEvent;
}

describe("hotkeyLabel", () => {
  it("规范写法转成给人看的，修饰键在前", () => {
    expect(hotkeyLabel("control+alt+Space")).toBe("Ctrl + Alt + Space");
    expect(hotkeyLabel("shift+F5")).toBe("Shift + F5");
    expect(hotkeyLabel("super+KeyK")).toBe("Win + K");
    expect(hotkeyLabel("control+Digit5")).toBe("Ctrl + 5");
    expect(hotkeyLabel("control+Comma")).toBe("Ctrl + ,");
  });

  it("修饰键按固定顺序显示，不看规范写法里的先后", () => {
    expect(hotkeyLabel("shift+control+alt+KeyJ")).toBe("Ctrl + Alt + Shift + J");
    expect(hotkeyLabel("shift+control+alt+super+KeyK")).toBe("Ctrl + Alt + Shift + Win + K");
  });
});

describe("hotkeyFromEvent", () => {
  it("修饰键在前、主键在后，字母数字用 Code 的写法", () => {
    expect(hotkeyFromEvent(key("k", "KeyK", { ctrlKey: true, altKey: true }))).toBe(
      "control+alt+KeyK",
    );
    expect(hotkeyFromEvent(key("5", "Digit5", { shiftKey: true }))).toBe("shift+Digit5");
    expect(hotkeyFromEvent(key("F5", "F5"))).toBe("F5");
    expect(hotkeyFromEvent(key(" ", "Space", { ctrlKey: true }))).toBe("control+Space");
  });

  it("修饰键的顺序与后端的规范写法一致，不看标志位的先后", () => {
    expect(hotkeyFromEvent(key("k", "KeyK", { altKey: true, ctrlKey: true }))).toBe(
      "control+alt+KeyK",
    );
    expect(
      hotkeyFromEvent(
        key("j", "KeyJ", { altKey: true, metaKey: true, ctrlKey: true, shiftKey: true }),
      ),
    ).toBe("shift+control+alt+super+KeyJ");
  });

  it("单独按修饰键或死键不算一组", () => {
    expect(hotkeyFromEvent(key("Control", "ControlLeft", { ctrlKey: true }))).toBeNull();
    expect(hotkeyFromEvent(key("Alt", "AltLeft", { altKey: true }))).toBeNull();
    expect(hotkeyFromEvent(key("Dead", "Dead"))).toBeNull();
  });
});
