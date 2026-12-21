use tauri::{Manager, State};

use crate::appearance::{self, AppearanceHost};
use crate::domain::{
    AppearanceDto, AutostartStatus, NotificationState, SETTING_APP_AUTOSTART,
    SETTING_DEBUG_ENABLED, SETTING_UI_THEME,
};
use crate::errors::AppError;
use crate::infrastructure::autostart;
use crate::services::log_service::LogService;
use crate::services::settings_service::SettingsService;
use crate::state::{AppState, AutostartState};

pub mod languages;
pub mod ocr;
pub mod runtimes;
pub mod scripts;
pub mod terminal;

pub use languages::*;
pub use ocr::*;
pub use runtimes::*;
pub use scripts::*;
pub use terminal::*;

#[tauri::command]
pub fn get_setting(state: State<'_, AppState>, key: String) -> Result<Option<String>, AppError> {
    SettingsService::get(&state.db, &key)
}

#[tauri::command]
pub fn set_setting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> Result<(), AppError> {
    SettingsService::set(&state.db, &key, &value)?;
    if key == SETTING_UI_THEME {
        appearance::sync_from_settings(&app);
    }
    if key == SETTING_DEBUG_ENABLED {
        tracing::info!(
            enabled = value,
            "debug setting changed (restart for full log level)"
        );
    }
    Ok(())
}

#[tauri::command]
pub fn get_appearance(host: State<'_, AppearanceHost>) -> Result<AppearanceDto, AppError> {
    Ok(host.snapshot())
}

#[tauri::command]
pub fn read_app_log(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    max_bytes: Option<u64>,
) -> Result<String, AppError> {
    require_debug(&state)?;
    LogService::read_tail(&app, max_bytes)
}

#[tauri::command]
pub fn clear_app_log(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    require_debug(&state)?;
    LogService::clear(&app)
}

#[tauri::command]
pub fn get_logs_dir(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, AppError> {
    require_debug(&state)?;
    LogService::logs_dir(&app)
}

#[tauri::command]
pub fn open_logs_dir(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    require_debug(&state)?;
    LogService::open_logs_dir(&app)
}

#[tauri::command]
pub fn open_devtools(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    require_debug(&state)?;
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::InternalError {
            message: "main window not found".into(),
        })?;
    window.open_devtools();
    tracing::info!("devtools opened");
    Ok(())
}

/// 当前运行的是不是 NSIS 安装版：打包器把包类型写进了可执行文件，便携版和开发模式下都是 false。
/// 只有安装版能原地升级，便携版只能引导去发布页。
#[tauri::command]
pub fn is_installed_build() -> bool {
    tauri::utils::platform::bundle_type() == Some(tauri::utils::config::BundleType::Nsis)
}

fn window_error(error: tauri::Error) -> AppError {
    AppError::coded("app.window_failed", error.to_string())
}

/// 关闭主窗口 = 收进托盘：只隐藏，界面和运行中的任务都保留。
#[tauri::command]
pub fn hide_main_window(window: tauri::WebviewWindow) -> Result<(), AppError> {
    window.hide().map_err(window_error)
}

/// 托盘左键：主窗口在屏幕上且在前台就收起，否则显示并聚焦。
#[tauri::command]
pub fn toggle_main_window(window: tauri::WebviewWindow) -> Result<(), AppError> {
    let shown = window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false);
    if shown {
        return window.hide().map_err(window_error);
    }
    // 还原过再显示：最小化的窗口直接 show 不会回到前台
    let _ = window.unminimize();
    window.show().map_err(window_error)?;
    window.set_focus().map_err(window_error)
}

/// 退出应用。进程结束前 `RunEvent::Exit` 会取消脚本运行、清掉全部终端会话。
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// 开机自启只有安装版支持：开发与便携构建不往系统里写自启项。
/// `effective` 是系统里自启项的实际状态，与设置对不上时设置页要提示。
#[tauri::command]
pub fn get_autostart(
    state: State<'_, AppState>,
    startup: State<'_, AutostartState>,
) -> Result<AutostartStatus, AppError> {
    let supported = is_installed_build();
    let enabled = SettingsService::get_autostart(&state.db)?.unwrap_or(supported);
    let (effective, lookup_error) = if supported {
        match autostart::is_enabled(&autostart::current_command()?) {
            Ok(effective) => (Some(effective), None),
            Err(error) => (None, Some(error.to_string())),
        }
    } else {
        (None, None)
    };
    Ok(AutostartStatus {
        supported,
        enabled,
        effective,
        startup_error: lookup_error.or_else(|| startup.startup_error()),
    })
}

/// 先写系统再记设置：写失败时设置保持原样，设置页的开关不动并显示原因。
#[tauri::command]
pub fn set_autostart(
    state: State<'_, AppState>,
    startup: State<'_, AutostartState>,
    enabled: bool,
) -> Result<(), AppError> {
    if !is_installed_build() {
        return Err(AppError::ValidationError {
            message: "autostart is only available in installed builds".into(),
        });
    }
    let command = autostart::current_command()?;
    if enabled {
        autostart::enable(&command)?;
    } else {
        autostart::disable()?;
    }
    SettingsService::set_raw(
        &state.db,
        SETTING_APP_AUTOSTART,
        if enabled { "true" } else { "false" },
    )?;
    startup.clear_startup_error();
    Ok(())
}

/// 系统层面的通知开关；设置页据此提示「系统里关了本应用的通知」。
#[tauri::command]
pub fn get_notification_state(app: tauri::AppHandle) -> NotificationState {
    NotificationState {
        system_enabled: crate::infrastructure::notifications::system_enabled(
            &app.config().identifier,
        ),
    }
}

/// 把文本写到用户在保存对话框里选的路径（输出另存、导出结果）。
#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), AppError> {
    std::fs::write(&path, content)
        .map_err(|e| AppError::coded("file.write_failed", format!("{}: {e}", path)))
}

fn require_debug(state: &State<'_, AppState>) -> Result<(), AppError> {
    if SettingsService::is_debug_enabled(&state.db)? {
        Ok(())
    } else {
        Err(AppError::ValidationError {
            message: "debug mode is disabled".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;

    /// 配置出错时构建照样成功：端点写错要到应用启动才炸，公钥写错（占位符、粘贴不全）更是
    /// 发出去的版本永远验签失败。两样都在门禁里拦。
    #[test]
    fn updater_config_is_accepted_and_pubkey_is_valid() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json"))
            .expect("tauri.conf.json parses");
        let updater = &config["plugins"]["updater"];

        serde_json::from_value::<tauri_plugin_updater::Config>(updater.clone())
            .expect("plugins.updater must parse as the updater plugin's Config");

        let pubkey = updater["pubkey"]
            .as_str()
            .expect("plugins.updater.pubkey must be set");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(pubkey)
            .expect("pubkey must be the base64 text printed by `tauri signer generate`");
        let text = String::from_utf8(decoded).expect("pubkey must be UTF-8 after decoding");
        minisign_verify::PublicKey::decode(&text)
            .expect("pubkey must be a valid updater public key");
    }
}
