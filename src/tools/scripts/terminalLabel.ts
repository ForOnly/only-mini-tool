/** 脚本终端子窗口的 label：同一脚本、同一运行时只开一个窗口（已开着就聚焦）。
 *  Tauri 的窗口 label 只允许 a-zA-Z0-9-/:_——运行时名称是自由文本，所以拼运行时 id；
 *  语言没有可用运行时时没有 id，用 none。 */
export function scriptTerminalLabel(scriptId: number, runtimeId: number | null): string {
  if (runtimeId == null) return `terminal-script-${scriptId}-rt-none`;
  return `terminal-script-${scriptId}-rt-${runtimeId}`;
}
