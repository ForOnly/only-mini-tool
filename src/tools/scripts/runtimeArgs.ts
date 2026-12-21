/** 运行时前缀参数在界面上的写法：后端存数组，表单里是一行文字。
 *  拆分规则在后端（`split_args`）：按空白切，双引号包住带空格的参数。这里只做反向的拼接。 */

/** 数组 → 一行文字。含空白或空串的参数加双引号，保证再拆回去还是同样的数组。 */
export function joinArgs(args: string[]): string {
  return args.map((arg) => (arg === "" || /\s/.test(arg) ? `"${arg}"` : arg)).join(" ");
}
