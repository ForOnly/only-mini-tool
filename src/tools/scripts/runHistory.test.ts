import { describe, expect, it } from "vitest";

import type { ScriptRunRecord } from "@/api/types";
import { historyExportPayload, paramsOf } from "@/tools/scripts/runHistory";

const record = (overrides: Partial<ScriptRunRecord>): ScriptRunRecord => ({
  id: 7,
  scriptId: 3,
  runId: "run-1",
  startedAt: "2026-12-30 06:00:00",
  durationMs: 1234,
  status: "completed",
  exitCode: 0,
  runtimeRef: "Python 3.11",
  command: "python x.py",
  params: { limit: "5", flag: "true" },
  hasOutput: true,
  ...overrides,
});

describe("runHistory", () => {
  it("paramsOf 丢掉契约里可能缺省的值（undefined 和 null 都算缺）", () => {
    // 契约写的是可缺省，后端实际会给出 null
    const loose = { a: "1", b: undefined, c: null } as unknown as ScriptRunRecord["params"];
    expect(paramsOf(record({ params: loose }))).toEqual({ a: "1" });
    expect(paramsOf(record({ params: {} }))).toEqual({});
  });

  it("导出内容：固定头 + 每条记录的运行字段与参数，不带输出和脚本 id", () => {
    const payload = historyExportPayload(
      3,
      "demo",
      [record({}), record({ id: 8, status: "failed", exitCode: 2, runId: undefined })],
      "2026-12-30T06:01:00.000Z",
    );
    expect(payload).toEqual({
      format: "only-mini-tool/script-runs",
      version: 1,
      script: { id: 3, name: "demo" },
      exportedAt: "2026-12-30T06:01:00.000Z",
      runs: [
        {
          id: 7,
          startedAt: "2026-12-30 06:00:00",
          durationMs: 1234,
          status: "completed",
          exitCode: 0,
          runtimeRef: "Python 3.11",
          command: "python x.py",
          params: { limit: "5", flag: "true" },
        },
        {
          id: 8,
          startedAt: "2026-12-30 06:00:00",
          durationMs: 1234,
          status: "failed",
          exitCode: 2,
          runtimeRef: "Python 3.11",
          command: "python x.py",
          params: { limit: "5", flag: "true" },
        },
      ],
    });
    expect(JSON.stringify(payload)).not.toContain("runId");
  });
});
