/** 库里的时间戳是 UTC 的「YYYY-MM-DD HH:MM:SS」：按本地时区显示；解析不了的原样返回。 */

function utcDate(stamp: string): Date | null {
  const date = new Date(`${stamp.replace(" ", "T")}Z`);
  return Number.isNaN(date.getTime()) ? null : date;
}

/** 完整的本地时间：2026/12/18 11:29:08 */
export function formatUtcStamp(stamp: string): string {
  const date = utcDate(stamp);
  return date ? date.toLocaleString() : stamp;
}

/** 短一些的本地时间（状态标签里放）：12/18 11:29 */
export function formatUtcShort(stamp: string): string {
  const date = utcDate(stamp);
  return date
    ? date.toLocaleString(undefined, {
        month: "numeric",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      })
    : stamp;
}
