/** 参数取值与 schema 的纯函数：表单页、后台运行与热键触发共用同一口径。 */

import type { ScriptParamDef } from "@/api/types";
import type { ErrorTranslate } from "@/utils/error";

/** 缺的值和空串用 schema 默认值补上，和运行时同一口径（空 = 用默认值）；布尔没默认值按 false。 */
export function withSchemaDefaults(
  values: Record<string, string>,
  schema: ScriptParamDef[],
): Record<string, string> {
  const next = { ...values };
  for (const def of schema) {
    if (next[def.key] === undefined || next[def.key] === "") {
      if (def.default !== undefined && def.default !== null) {
        next[def.key] = String(def.default);
      } else if (def.type === "boolean") {
        next[def.key] = "false";
      } else {
        next[def.key] = next[def.key] ?? "";
      }
    }
  }
  return next;
}

/** 没填的必填参数 key。值为空但有默认值不算缺（运行时会用默认值），布尔不要求填。 */
export function missingRequiredKeys(
  schema: ScriptParamDef[],
  values: Record<string, string>,
): Set<string> {
  return new Set(
    schema
      .filter(
        (def) =>
          def.required &&
          def.type !== "boolean" &&
          !(values[def.key] ?? "").trim() &&
          !(def.default ?? "").trim(),
      )
      .map((def) => def.key),
  );
}

/** secret 参数的 key：这类值只留在内存里，不落盘、不进运行历史。 */
export function secretKeys(schema: ScriptParamDef[]): Set<string> {
  return new Set(schema.filter((def) => def.type === "secret").map((def) => def.key));
}

/** number 的取值不是数或超出范围时的一句提示；空值不在这里管（必填另有提示）。 */
function rangeIssue(
  def: ScriptParamDef,
  value: string | undefined,
  t: ErrorTranslate,
): string | null {
  if (def.type !== "number") return null;
  const raw = (value ?? "").trim();
  if (!raw) return null;
  const num = Number(raw);
  if (Number.isNaN(num)) return t("scripts.paramNotNumber", {});
  if (def.min != null && num < def.min) {
    return def.max != null
      ? t("scripts.paramRangeBoth", { min: def.min, max: def.max })
      : t("scripts.paramRangeMin", { min: def.min });
  }
  if (def.max != null && num > def.max) {
    return def.min != null
      ? t("scripts.paramRangeBoth", { min: def.min, max: def.max })
      : t("scripts.paramRangeMax", { max: def.max });
  }
  return null;
}

/** 点运行前的表单校验：没过的 key → 就地提示（必填没填、数字不是数或超出范围）。 */
export function formIssues(
  schema: ScriptParamDef[],
  values: Record<string, string>,
  t: ErrorTranslate,
): Map<string, string> {
  const issues = new Map<string, string>();
  for (const def of schema) {
    const issue = missingRequiredKeys([def], values).has(def.key)
      ? t("scripts.paramRequiredMissing", {})
      : rangeIssue(def, values[def.key], t);
    if (issue) issues.set(def.key, issue);
  }
  return issues;
}
