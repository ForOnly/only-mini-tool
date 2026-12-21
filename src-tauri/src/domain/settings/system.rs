//! 系统级 settings 键（ui.* / app.*）。

use serde::Serialize;
use ts_rs::TS;

/// 主题偏好：`system` / `light` / `dark`。
pub const SETTING_UI_THEME: &str = "ui.theme";

/// 界面语言：`system` / `zh-CN` / `en`。
pub const SETTING_UI_LOCALE: &str = "ui.locale";
pub const LOCALES: [&str; 2] = ["zh-CN", "en"];

/// 可选调试：`"true"` / `"false"`。开启后设置页可查看日志；启动时 DEBUG 级别写文件。
pub const SETTING_DEBUG_ENABLED: &str = "app.debug_enabled";

/// 关闭主窗口时的行为：`tray` 收进托盘，`quit` 走退出保护后退出。
pub const SETTING_APP_CLOSE_BEHAVIOR: &str = "app.close_behavior";

/// 开机自启：`"true"` / `"false"`。没写过时按是否安装版取默认。
pub const SETTING_APP_AUTOSTART: &str = "app.autostart";

/// 系统通知：总开关与分类开关，值都是 `"true"` / `"false"`。
pub const SETTING_APP_NOTIFY_ENABLED: &str = "app.notify_enabled";
pub const SETTING_APP_NOTIFY_SCRIPT: &str = "app.notify_script";
pub const SETTING_APP_NOTIFY_OCR: &str = "app.notify_ocr";
pub const SETTING_APP_NOTIFY_UPDATE: &str = "app.notify_update";

/// 快速启动器的全局快捷键（规范写法见 `domain::hotkey`）；空串 = 不绑定。
pub const SETTING_APP_HOTKEY_LAUNCHER: &str = "app.hotkey_launcher";
pub const DEFAULT_APP_HOTKEY_LAUNCHER: &str = "control+alt+Space";

/// 截图识别的全局快捷键；空串 = 不绑定。
pub const SETTING_APP_HOTKEY_SCREENSHOT: &str = "app.hotkey_screenshot";
pub const DEFAULT_APP_HOTKEY_SCREENSHOT: &str = "control+alt+KeyO";

/// 安装更新前的标记：安装器会用原参数重启应用，带上它下次启动要显示主窗口。
pub const SETTING_APP_SHOW_WINDOW_NEXT_START: &str = "app.show_window_next_start";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum CloseBehavior {
    /// 收进托盘，应用继续在后台
    Tray,
    /// 走退出保护，确认后退出
    Quit,
}

impl CloseBehavior {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "tray" => Some(Self::Tray),
            "quit" => Some(Self::Quit),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tray => "tray",
            Self::Quit => "quit",
        }
    }
}

/// 开机自启的现状。`supported` 为 false（开发与便携版）时设置页不给开关。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct AutostartStatus {
    pub supported: bool,
    /// 设置里记的开关
    pub enabled: bool,
    /// 系统里的自启项现在是否真的在；查询失败或不支持时为 None
    #[ts(optional)]
    pub effective: Option<bool>,
    /// 启动时把系统里的自启项对齐到设置失败了，原因写在这里
    #[ts(optional)]
    pub startup_error: Option<String>,
}

/// 系统层面的通知开关。通知插件在桌面端恒报「已授权」，用户在系统设置里关掉时只有这里知道。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct NotificationState {
    pub system_enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::CloseBehavior;

    #[test]
    fn close_behavior_roundtrip() {
        for value in [CloseBehavior::Tray, CloseBehavior::Quit] {
            assert_eq!(CloseBehavior::parse(value.as_str()), Some(value));
        }
        assert_eq!(CloseBehavior::parse("exit"), None);
    }
}
