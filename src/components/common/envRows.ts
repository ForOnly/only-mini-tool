/** 环境变量行编辑器的行规则（纯函数，可单测）。
 *  行按下标复用输入框，「留在组件里的行」必须原位不动，否则输入焦点会串到别的行上。 */

export interface EnvRow {
  key: string;
  value: string;
}

/** 与前面某行同键的行：下标集合。键不分大小写（Windows 环境变量名不区分）。 */
export function duplicateEnvRowIndexes(rows: EnvRow[]): Set<number> {
  const seen = new Set<string>();
  const duplicates = new Set<number>();
  rows.forEach((row, index) => {
    const key = row.key.trim().toUpperCase();
    if (!key) return;
    if (seen.has(key)) duplicates.add(index);
    seen.add(key);
  });
  return duplicates;
}

/** 留在组件里、不发给父组件的行：空键行，以及重复键行（发出去会互相覆盖）。 */
export function localEnvRowIndexes(rows: EnvRow[]): Set<number> {
  const local = duplicateEnvRowIndexes(rows);
  rows.forEach((row, index) => {
    if (!row.key.trim()) local.add(index);
  });
  return local;
}

/** 对外报出的行。 */
export function reportedEnvRows(rows: EnvRow[]): EnvRow[] {
  const local = localEnvRowIndexes(rows);
  return rows.filter((_, index) => !local.has(index));
}

/** 重复的键名（去空白、去重），给调用方在保存 / 运行前提示。 */
export function duplicateEnvKeys(rows: EnvRow[]): string[] {
  const duplicates = duplicateEnvRowIndexes(rows);
  const keys = rows.filter((_, index) => duplicates.has(index)).map((row) => row.key.trim());
  return keys.filter((key, index) => keys.indexOf(key) === index);
}

/** 父组件回环后的行：本地行原位保留，其余各行认领父组件那边同一个键的行；
 *  父组件多出的接在后面，已经没有的去掉。 */
export function mergeEnvRows(current: EnvRow[], incoming: EnvRow[]): EnvRow[] {
  const local = localEnvRowIndexes(current);
  const rest = [...incoming];
  const merged: EnvRow[] = [];
  current.forEach((row, index) => {
    if (local.has(index)) {
      merged.push(row);
      return;
    }
    // 认键不认位置：父组件那边可能重排（对象键的顺序）或去了空白
    const key = row.key.trim();
    const hit = rest.findIndex((candidate) => candidate.key.trim() === key);
    const next = hit >= 0 ? rest.splice(hit, 1)[0] : rest.shift();
    if (next) merged.push(next);
  });
  return [...merged, ...rest];
}
