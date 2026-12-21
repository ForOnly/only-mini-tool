/** 系统级 settings 键（ui.* / app.*）。与 Rust `domain::settings::system` 对齐。 */
export const UI_THEME = "ui.theme" as const;
export const UI_LOCALE = "ui.locale" as const;
export const DEBUG_ENABLED = "app.debug_enabled" as const;
/** 关闭主窗口：`tray` 收进托盘，`quit` 走退出保护后退出 */
export const CLOSE_BEHAVIOR = "app.close_behavior" as const;
export const NOTIFY_ENABLED = "app.notify_enabled" as const;
export const NOTIFY_SCRIPT = "app.notify_script" as const;
export const NOTIFY_OCR = "app.notify_ocr" as const;
export const NOTIFY_UPDATE = "app.notify_update" as const;
/** 快速启动器的全局快捷键（规范写法）；空串 = 不绑定 */
export const HOTKEY_LAUNCHER = "app.hotkey_launcher" as const;
/** 截图识别的全局快捷键（规范写法）；空串 = 不绑定 */
export const HOTKEY_SCREENSHOT = "app.hotkey_screenshot" as const;
/** 安装更新前的标记：安装器按原参数重启，带上它下次启动要显示主窗口 */
export const SHOW_WINDOW_NEXT_START = "app.show_window_next_start" as const;
