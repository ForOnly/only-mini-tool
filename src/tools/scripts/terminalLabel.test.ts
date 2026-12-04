import { describe, expect, it } from "vitest";

import { scriptTerminalLabel } from "@/tools/scripts/terminalLabel";

describe("scriptTerminalLabel", () => {
  it("只含 Tauri 窗口 label 允许的字符", () => {
    const allowed = /^[A-Za-z0-9/:_-]+$/;
    expect(scriptTerminalLabel(3, ".venv")).toMatch(allowed);
    expect(scriptTerminalLabel(3, null)).toMatch(allowed);
    expect(scriptTerminalLabel(3, "web-scraper_2")).toMatch(allowed);
  });

  it("三种环境互不撞名", () => {
    const labels = [
      scriptTerminalLabel(3, null),
      scriptTerminalLabel(3, ".venv"),
      scriptTerminalLabel(3, "global"),
      scriptTerminalLabel(3, "workspace"),
      scriptTerminalLabel(3, "named-workspace"),
    ];
    expect(new Set(labels).size).toBe(labels.length);
  });
});
