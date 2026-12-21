/** 超时在界面上按秒填，库里存的是毫秒。范围由后端校验（1 秒 – 24 小时）。 */

/** 输入框里的秒数 → 毫秒。留空是「没设」（单脚本跟随全局默认）；非法输入返回 undefined。 */
export function timeoutMsFromInput(text: string): number | undefined {
  const trimmed = text.trim();
  if (!trimmed) return undefined;
  const seconds = Number(trimmed);
  return Number.isFinite(seconds) ? Math.round(seconds * 1000) : undefined;
}

export function timeoutInputText(timeoutMs: number | null | undefined): string {
  return timeoutMs == null ? "" : String(timeoutMs / 1000);
}
