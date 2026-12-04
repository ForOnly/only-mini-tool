/** 脚本终端子窗口的 label：同一脚本、同一运行环境只开一个窗口（已开着就聚焦）。
 *  Tauri 的窗口 label 只允许 a-zA-Z0-9-/:_——workspace `.venv` 的点不能直接拼进去；
 *  环境统一带类别前缀，命名 venv 的名字（字母数字 _ -）不可能等于 `global` / `workspace`。 */
export function scriptTerminalLabel(scriptId: number, venvName: string | null): string {
  if (venvName == null) return `terminal-script-${scriptId}-global`;
  if (venvName === ".venv") return `terminal-script-${scriptId}-workspace`;
  return `terminal-script-${scriptId}-named-${venvName}`;
}
