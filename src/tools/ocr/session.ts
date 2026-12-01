import { useOcrStore } from "@/tools/ocr/ocrStore";

/** OCR 工具会话：关闭时释放在途识别与临时文件；状态随 store 销毁（见 registry 的 stores）。 */
export const ocrSession = {
  async dispose(): Promise<void> {
    await useOcrStore().release();
  },
};
