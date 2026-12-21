/** 脚本详情页的模式：运行（默认）看参数、输出与历史，编辑是原来的编辑器布局。
 *  每个脚本记住上次用的模式。 */

export type DetailMode = "run" | "edit";

const STORAGE_PREFIX = "scripts.mode.";

function keyOf(scriptId: number): string {
  return `${STORAGE_PREFIX}${scriptId}`;
}

/** 读不出来、存的不是认识的值，一律回到运行模式。 */
export function loadMode(scriptId: number): DetailMode {
  try {
    return localStorage.getItem(keyOf(scriptId)) === "edit" ? "edit" : "run";
  } catch {
    return "run";
  }
}

export function saveMode(scriptId: number, mode: DetailMode): void {
  try {
    localStorage.setItem(keyOf(scriptId), mode);
  } catch {
    /* 存储不可用：本次会话内仍生效 */
  }
}

export function removeMode(scriptId: number): void {
  try {
    localStorage.removeItem(keyOf(scriptId));
  } catch {
    /* 存储不可用：没有东西可清 */
  }
}
