import { writeText } from "@tauri-apps/plugin-clipboard-manager";

/** 把文本写进系统剪贴板。走 tauri 插件而不是 navigator.clipboard：后者要求调用方文档有焦点，
 *  焦点在别的窗口上时复制会直接报 Document is not focused。 */
export function copyTextToClipboard(text: string): Promise<void> {
  return writeText(text);
}
