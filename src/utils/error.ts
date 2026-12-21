export interface AppErrorPayload {
  code?: string;
  message?: string;
}

export function getErrorCode(error: unknown): string | null {
  if (error && typeof error === "object" && "code" in error) {
    const code = (error as AppErrorPayload).code;
    return typeof code === "string" ? code : null;
  }
  return null;
}

/** IPC code `ocr.not_configured` → i18n key `errors.ocr.not_configured` */
export function errorI18nKey(code: string): string {
  return `errors.${code}`;
}

/** 兼容 vue-i18n 的 t：文案里的 `{detail}` 由后端原文插值 */
export type ErrorTranslate = (key: string, params: Record<string, unknown>) => string;

export function formatAppError(error: unknown, translate?: ErrorTranslate): string {
  const code = getErrorCode(error);
  const message = errorMessage(error);
  if (code && translate) {
    const key = errorI18nKey(code);
    const localized = translate(key, { detail: message ?? "" });
    if (localized && localized !== key) {
      return localized;
    }
  }

  if (message) {
    return message;
  }
  if (typeof error === "string") {
    return error;
  }
  return translate?.("errors.unknown", {}) ?? "Unknown error";
}

/** 带码错误里后端给的原文（一般是detail）；没有返回 null */
export function errorMessage(error: unknown): string | null {
  if (error && typeof error === "object" && "message" in error) {
    const message = (error as AppErrorPayload).message;
    if (typeof message === "string" && message.length > 0) {
      return message;
    }
  }
  return null;
}
