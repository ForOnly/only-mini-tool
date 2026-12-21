import { invoke } from "@tauri-apps/api/core";

import type {
  OcrEngineSettingsSave,
  OcrEngineTestResult,
  OcrHistoryEntry,
  OcrHistoryQuery,
  OcrHistorySource,
  OcrOutcome,
  OcrSettingsBundle,
  OcrSettingsSave,
  ScreenRegion,
} from "./types";

/** `engine`：识别页临时切换的引擎；不传用配置里的默认引擎。`source` 记进识别历史。 */
export function recognizeImage(
  path: string,
  engine?: string,
  source: OcrHistorySource = "file",
): Promise<OcrOutcome> {
  return invoke<OcrOutcome>("recognize_image", { path, engine, source });
}

export function cancelRecognize(): Promise<void> {
  return invoke("cancel_recognize");
}

export function stageImageFile(path: string): Promise<string> {
  return invoke<string>("stage_image_file", { path });
}

export function stageImageBytes(bytes: number[] | Uint8Array, ext: string): Promise<string> {
  const payload = bytes instanceof Uint8Array ? Array.from(bytes) : bytes;
  return invoke<string>("stage_image_bytes", { bytes: payload, ext });
}

export function saveClipboardImage(): Promise<string> {
  return invoke<string>("save_clipboard_image");
}

export function rotateImageOrientation(path: string, degrees: number): Promise<string> {
  return invoke<string>("rotate_image_orientation", { path, degrees });
}

export function clearOcrTemp(): Promise<void> {
  return invoke("clear_ocr_temp");
}

/** 文件夹下能直接识别的图片，按文件名排序。 */
export function listImageFiles(dir: string): Promise<string[]> {
  return invoke<string[]>("list_image_files", { dir });
}

export function getOcrSettings(): Promise<OcrSettingsBundle> {
  return invoke<OcrSettingsBundle>("get_ocr_settings");
}

/** 与引擎无关的全局设置（默认引擎、超时、面板位置、历史库、截图自动复制）。 */
export function saveOcrSettings(payload: OcrSettingsSave): Promise<void> {
  return invoke("save_ocr_settings", { payload });
}

/** 保存一个引擎的字段；默认引擎不跟着变。 */
export function saveOcrEngineSettings(payload: OcrEngineSettingsSave): Promise<void> {
  return invoke("save_ocr_engine_settings", { payload });
}

/** 用表单里的当前值拿内置样图真识别一次。 */
export function testOcrEngine(payload: OcrEngineSettingsSave): Promise<OcrEngineTestResult> {
  return invoke<OcrEngineTestResult>("test_ocr_engine", { payload });
}

export function listOcrHistory(query: OcrHistoryQuery): Promise<OcrHistoryEntry[]> {
  return invoke<OcrHistoryEntry[]>("list_ocr_history", { query });
}

export function getOcrHistory(id: number): Promise<OcrHistoryEntry> {
  return invoke<OcrHistoryEntry>("get_ocr_history", { id });
}

export function deleteOcrHistory(id: number): Promise<void> {
  return invoke("delete_ocr_history", { id });
}

export function clearOcrHistory(): Promise<void> {
  return invoke("clear_ocr_history");
}

/** 进入截图框选：定格各显示器此刻的画面，返回显示器的块数。 */
export function beginScreenshot(): Promise<number> {
  return invoke<number>("begin_screenshot");
}

/** 从定格的画面里裁出选区，返回临时目录里的 PNG 路径。 */
export function captureScreenRegion(region: ScreenRegion): Promise<string> {
  return invoke<string>("capture_screen_region", { region });
}

/** 结束截图框选（选完或取消都调）。 */
export function endScreenshot(): Promise<void> {
  return invoke("end_screenshot");
}
