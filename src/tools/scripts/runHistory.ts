/** 运行历史的纯函数：记录里参数的取值、导出成 JSON 时的内容。 */

import type { ScriptRunRecord } from "@/api/types";

export const HISTORY_EXPORT_FORMAT = "only-mini-tool/script-runs";

/** 契约里值可能缺省（ts-rs 对 HashMap 的宽松写法）；后端实际只写字符串，缺的丢掉 */
export function paramsOf(record: ScriptRunRecord): Record<string, string> {
  return Object.fromEntries(
    Object.entries(record.params).filter((entry): entry is [string, string] => entry[1] != null),
  );
}

/** 导出这个脚本的全部运行记录（调用方不看面板上的搜索 / 筛选）。记录里的参数在落库时就滤掉了 secret */
export function historyExportPayload(
  scriptId: number,
  scriptName: string,
  records: ScriptRunRecord[],
  exportedAt = new Date().toISOString(),
) {
  return {
    format: HISTORY_EXPORT_FORMAT,
    version: 1,
    script: { id: scriptId, name: scriptName },
    exportedAt,
    runs: records.map((record) => ({
      id: record.id,
      startedAt: record.startedAt,
      durationMs: record.durationMs,
      status: record.status,
      exitCode: record.exitCode,
      runtimeRef: record.runtimeRef,
      command: record.command,
      params: paramsOf(record),
    })),
  };
}
