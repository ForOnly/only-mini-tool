/** 「保存 (Ctrl+S)」：按钮的可访问名称与悬停提示带上快捷键 */
export function keyHint(label: string, keys: string): string {
  return `${label} (${keys})`;
}
