import { describe, expect, it } from "vitest";

import { scriptTerminalLabel } from "@/tools/scripts/terminalLabel";

describe("scriptTerminalLabel", () => {
  it("只含 Tauri 窗口 label 允许的字符", () => {
    const allowed = /^[A-Za-z0-9/:_-]+$/;
    expect(scriptTerminalLabel(3, 12)).toMatch(allowed);
    expect(scriptTerminalLabel(3, null)).toMatch(allowed);
  });

  it("不同脚本、不同运行时、没有运行时互不撞名", () => {
    const labels = [
      scriptTerminalLabel(3, null),
      scriptTerminalLabel(3, 1),
      scriptTerminalLabel(3, 2),
      scriptTerminalLabel(4, 1),
    ];
    expect(new Set(labels).size).toBe(labels.length);
  });
});
