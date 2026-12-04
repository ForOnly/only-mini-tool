import type { ScriptRunStatus } from "@/api/types";
import { i18n } from "@/i18n";

const STATUS_KEY: Record<ScriptRunStatus, string> = {
  completed: "scripts.runStatusCompleted",
  failed: "scripts.runStatusFailed",
  cancelled: "scripts.runStatusCancelled",
  timedOut: "scripts.runStatusTimedOut",
};

export function runStatusLabel(status: ScriptRunStatus): string {
  return i18n.global.t(STATUS_KEY[status]);
}

/** 状态之后的部分：「退出码 0 · 耗时 1.2s」。取消 / 超时是工具杀的进程，退出码没有意义，只给耗时。 */
export function runDetailText(
  status: ScriptRunStatus,
  exitCode: number | null | undefined,
  durationMs: number,
): string {
  const detail = [i18n.global.t("scripts.runDuration", { duration: formatDuration(durationMs) })];
  if (status === "completed" || status === "failed") {
    detail.unshift(i18n.global.t("scripts.exitCode", { code: exitCode ?? "—" }));
  }
  return detail.join(" · ");
}

/** 毫秒 → "230ms" / "1.2s" / "12s" */
export function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  const secs = ms / 1000;
  return `${secs < 10 ? secs.toFixed(1) : Math.round(secs)}s`;
}

/** SQLite 的 UTC 时间（`YYYY-MM-DD HH:MM:SS`）→ 本地「月-日 时:分」。 */
export function formatRunTime(utc: string): string {
  const date = new Date(utc.replace(" ", "T") + "Z");
  if (Number.isNaN(date.getTime())) return utc;
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
