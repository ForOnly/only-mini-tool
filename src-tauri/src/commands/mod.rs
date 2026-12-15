use tauri::{Manager, State};

use crate::appearance::{self, AppearanceHost};
use crate::domain::{
    AppearanceDto, OcrResult, OcrSettingsBundle, OcrSettingsSave, SETTING_DEBUG_ENABLED,
    SETTING_UI_THEME,
};
use crate::errors::AppError;
use crate::services::log_service::LogService;
use crate::services::ocr::OcrService;
use crate::services::settings_service::SettingsService;
use crate::state::AppState;

pub mod scripts;
pub mod terminal;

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

#[tauri::command]
pub async fn recognize_image(
    state: State<'_, AppState>,
    path: String,
    engine: Option<String>,
) -> Result<OcrResult, AppError> {
    OcrService::recognize(&state.db, &path, engine.as_deref()).await
}

#[tauri::command]
pub fn cancel_recognize() -> Result<(), AppError> {
    OcrService::cancel_recognize();
    Ok(())
}

#[tauri::command]
pub fn get_ocr_settings(state: State<'_, AppState>) -> Result<OcrSettingsBundle, AppError> {
    OcrService::get_settings(&state.db)
}

#[tauri::command]
pub fn save_ocr_settings(
    state: State<'_, AppState>,
    payload: OcrSettingsSave,
) -> Result<(), AppError> {
    OcrService::save_settings(&state.db, payload)
}

#[tauri::command]
pub fn stage_image_file(app: tauri::AppHandle, path: String) -> Result<String, AppError> {
    let started = std::time::Instant::now();
    let staged = OcrService::stage_image_file(&app, &path);
    tracing::info!(
        "[timing] stage_image_file {}ms",
        started.elapsed().as_millis()
    );
    staged
}

#[tauri::command]
pub fn stage_image_bytes(
    app: tauri::AppHandle,
    bytes: Vec<u8>,
    ext: String,
) -> Result<String, AppError> {
    OcrService::stage_image_bytes(&app, bytes, ext)
}

#[tauri::command]
pub fn save_clipboard_image(app: tauri::AppHandle) -> Result<String, AppError> {
    let started = std::time::Instant::now();
    let staged = OcrService::save_clipboard_image(&app);
    tracing::info!(
        "[timing] save_clipboard_image {}ms",
        started.elapsed().as_millis()
    );
    staged
}

#[tauri::command]
pub fn rotate_image_orientation(
    app: tauri::AppHandle,
    path: String,
    degrees: i32,
) -> Result<String, AppError> {
    let started = std::time::Instant::now();
    let rotated = OcrService::rotate_image_orientation(&app, &path, degrees);
    tracing::info!(
        "[timing] rotate_image_orientation {}ms",
        started.elapsed().as_millis()
    );
    rotated
}

#[tauri::command]
pub fn clear_ocr_temp(app: tauri::AppHandle) -> Result<(), AppError> {
    OcrService::clear_ocr_temp(&app)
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
