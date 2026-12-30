/** 脚本名直接当文件名的词干：换掉 Windows 路径里不能用的字符（导出脚本包、导出运行历史共用） */
export function scriptFileStem(name: string): string {
  const cleaned = name.replace(/[\\/:*?"<>|]/g, "_").trim();
  return cleaned || "script";
}
