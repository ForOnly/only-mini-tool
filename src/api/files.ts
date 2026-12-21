import { invoke } from "@tauri-apps/api/core";

/** 把文本写到指定路径（保存对话框选出来的），UTF-8。 */
export function writeTextFile(path: string, content: string): Promise<void> {
  return invoke("write_text_file", { path, content });
}
