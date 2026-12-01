//! 进程级外观：偏好在设置，解析在宿主，WebView 只认 resolved。
//!
//! 窗口原生主题与 `<html data-scheme>` 是两条线：原生主题按偏好设置到每个窗口，
//! 「跟随系统」时不指定（None），系统切换深浅色时窗口才会收到 `ThemeChanged`；
//! 解析结果变化后广播 `appearance-changed`，各窗口据此改写 data-scheme。

use std::sync::Mutex;

use tauri::{AppHandle, Manager, Theme};

use crate::domain::{AppEvent, AppearanceDto, ColorScheme, UiTheme};
use crate::infrastructure::events;
use crate::services::settings_service::SettingsService;
use crate::state::AppState;

pub struct AppearanceHost {
    inner: Mutex<Snapshot>,
}

#[derive(Clone, Copy)]
struct Snapshot {
    preference: UiTheme,
    os: ColorScheme,
    resolved: ColorScheme,
    /// 尚未下发过；首次应用时即使快照没变也要设置窗口并广播
    applied: bool,
}

impl AppearanceHost {
    pub fn new(preference: UiTheme, os: ColorScheme) -> Self {
        Self {
            inner: Mutex::new(Snapshot {
                preference,
                os,
                resolved: preference.resolve(os),
                applied: false,
            }),
        }
    }

    pub fn snapshot(&self) -> AppearanceDto {
        let snap = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        AppearanceDto {
            preference: snap.preference,
            resolved: snap.resolved,
        }
    }

    fn preference(&self) -> UiTheme {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .preference
    }

    /// 记录新快照，返回是否需要下发（首次、解析结果或偏好发生变化）。
    fn record(&self, preference: UiTheme, os: ColorScheme, resolved: ColorScheme) -> bool {
        let mut snap = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let changed = !snap.applied || snap.resolved != resolved || snap.preference != preference;
        snap.preference = preference;
        snap.os = os;
        snap.resolved = resolved;
        snap.applied = true;
        changed
    }
}

pub fn query_os_theme() -> ColorScheme {
    #[cfg(windows)]
    {
        if let Some(scheme) = os_theme_from_registry() {
            return scheme;
        }
    }
    ColorScheme::Light
}

pub fn sync(app: &AppHandle, preference: UiTheme) {
    apply(app, preference, query_os_theme());
}

pub fn sync_from_settings(app: &AppHandle) {
    let preference = app
        .try_state::<AppState>()
        .and_then(|state| SettingsService::get_ui_theme(&state.db).ok())
        .unwrap_or(UiTheme::System);
    sync(app, preference);
}

/// 系统深浅色变化（窗口原生主题为跟随时才会收到）。
pub fn on_os_theme_changed(app: &AppHandle, theme: Theme) {
    let os = match theme {
        Theme::Dark => ColorScheme::Dark,
        _ => ColorScheme::Light,
    };
    let preference = app
        .try_state::<AppearanceHost>()
        .map(|host| host.preference())
        .unwrap_or(UiTheme::System);
    apply(app, preference, os);
}

/// 新建窗口按当前偏好补设原生主题（子窗口由前端按需创建，晚于启动）。
pub fn apply_to_window(app: &AppHandle, label: &str) {
    let preference = app
        .try_state::<AppearanceHost>()
        .map(|host| host.preference())
        .unwrap_or(UiTheme::System);
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.set_theme(native_theme(preference));
    }
}

fn apply(app: &AppHandle, preference: UiTheme, os: ColorScheme) {
    let resolved = preference.resolve(os);
    let changed = match app.try_state::<AppearanceHost>() {
        Some(host) => host.record(preference, os, resolved),
        None => false,
    };
    if !changed {
        return;
    }
    let theme = native_theme(preference);
    for window in app.webview_windows().values() {
        let _ = window.set_theme(theme);
    }
    events::emit(
        app,
        AppEvent::AppearanceChanged,
        AppearanceDto {
            preference,
            resolved,
        },
    );
}

fn native_theme(preference: UiTheme) -> Option<Theme> {
    match preference {
        UiTheme::System => None,
        UiTheme::Light => Some(Theme::Light),
        UiTheme::Dark => Some(Theme::Dark),
    }
}

#[cfg(windows)]
fn os_theme_from_registry() -> Option<ColorScheme> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()?;
    let data: u32 = key.get_value("AppsUseLightTheme").ok()?;
    Some(if data == 0 {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    })
}
