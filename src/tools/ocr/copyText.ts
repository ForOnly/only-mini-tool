import { writeText } from "@tauri-apps/plugin-clipboard-manager";

/** 将文本写入系统剪贴板。走 tauri 插件而不是 navigator.clipboard：后者要求调用方文档有焦点，
 *  焦点在结果浮层上时主窗口里复制会直接报 Document is not focused。 */
export async function copyTextToClipboard(text: string): Promise<void> {
  await writeText(text);
}

/** 从 PasteEvent 的 clipboardData 提取第一张图片。 */
export function extractClipboardImageBlob(data: DataTransfer | null): Blob | null {
  if (!data) {
    return null;
  }
  for (const item of Array.from(data.items)) {
    if (item.kind === "file" && item.type.startsWith("image/")) {
      const file = item.getAsFile();
      if (file) {
        return file;
      }
    }
  }
  for (const file of Array.from(data.files)) {
    if (file.type.startsWith("image/")) {
      return file;
    }
  }
  return null;
}

export function extFromImageBlob(blob: Blob): string {
  const mime = blob.type.toLowerCase();
  if (mime.includes("jpeg") || mime.includes("jpg")) {
    return "jpg";
  }
  if (mime.includes("webp")) {
    return "webp";
  }
  if (mime.includes("gif")) {
    return "gif";
  }
  if (mime.includes("bmp")) {
    return "bmp";
  }
  if (blob instanceof File) {
    const match = /\.([a-z0-9]+)$/i.exec(blob.name);
    if (match) {
      return match[1].toLowerCase();
    }
  }
  return "png";
}
