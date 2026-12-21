//! OCR 命令：识别与取消、配置、图片入库、识别历史、截图取图。

use tauri::{AppHandle, State};

use crate::domain::{
    OcrEngineSettingsSave, OcrEngineTestResult, OcrHistoryEntry, OcrHistoryQuery, OcrHistorySource,
    OcrOutcome, OcrSettingsBundle, OcrSettingsSave, ScreenRegion,
};
use crate::errors::AppError;
use crate::services::ocr::{OcrHistoryService, OcrService};
use crate::state::AppState;

/// `source` 是这次识别的来源（进历史库时记下），缺省按打开的文件算。
#[tauri::command]
pub async fn recognize_image(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    engine: Option<String>,
    source: Option<String>,
) -> Result<OcrOutcome, AppError> {
    let source = match source.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => OcrHistorySource::File,
        Some(raw) => OcrHistorySource::parse(raw).ok_or_else(|| AppError::ValidationError {
            message: format!("unknown ocr source: {raw}"),
        })?,
    };
    OcrService::recognize(&app, &state.db, &path, engine.as_deref(), source).await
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
pub fn save_ocr_engine_settings(
    state: State<'_, AppState>,
    payload: OcrEngineSettingsSave,
) -> Result<(), AppError> {
    OcrService::save_engine_settings(&state.db, payload)
}

#[tauri::command]
pub async fn test_ocr_engine(
    state: State<'_, AppState>,
    payload: OcrEngineSettingsSave,
) -> Result<OcrEngineTestResult, AppError> {
    OcrService::test_engine(&state.db, payload).await
}

#[tauri::command]
pub fn list_image_files(dir: String) -> Result<Vec<String>, AppError> {
    OcrService::list_image_files(&dir)
}

#[tauri::command]
pub fn stage_image_file(app: AppHandle, path: String) -> Result<String, AppError> {
    let started = std::time::Instant::now();
    let staged = OcrService::stage_image_file(&app, &path);
    tracing::info!(
        "[timing] stage_image_file {}ms",
        started.elapsed().as_millis()
    );
    staged
}

#[tauri::command]
pub fn stage_image_bytes(app: AppHandle, bytes: Vec<u8>, ext: String) -> Result<String, AppError> {
    OcrService::stage_image_bytes(&app, bytes, ext)
}

#[tauri::command]
pub fn save_clipboard_image(app: AppHandle) -> Result<String, AppError> {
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
    app: AppHandle,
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
pub fn clear_ocr_temp(app: AppHandle) -> Result<(), AppError> {
    OcrService::clear_ocr_temp(&app)
}

#[tauri::command]
pub fn list_ocr_history(
    app: AppHandle,
    state: State<'_, AppState>,
    query: OcrHistoryQuery,
) -> Result<Vec<OcrHistoryEntry>, AppError> {
    OcrHistoryService::list(&app, &state.db, query)
}

#[tauri::command]
pub fn get_ocr_history(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<OcrHistoryEntry, AppError> {
    OcrHistoryService::get(&app, &state.db, id)
}

#[tauri::command]
pub fn delete_ocr_history(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    OcrHistoryService::delete(&app, &state.db, id)
}

#[tauri::command]
pub fn clear_ocr_history(app: AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    OcrHistoryService::clear(&app, &state.db)
}

/// 进入截图框选：把各显示器此刻的画面定格在后端内存里，返回显示器的块数。
/// 拷屏要几十毫秒，放到阻塞线程上做，不卡主线程。
#[tauri::command]
pub async fn begin_screenshot() -> Result<usize, AppError> {
    tauri::async_runtime::spawn_blocking(OcrService::begin_screenshot)
        .await
        .map_err(|error| AppError::InternalError {
            message: format!("screenshot capture task failed: {error}"),
        })?
}

/// 从定格的画面里裁出选区，写成临时目录里的 PNG。
#[tauri::command]
pub async fn capture_screen_region(
    app: AppHandle,
    region: ScreenRegion,
) -> Result<String, AppError> {
    tauri::async_runtime::spawn_blocking(move || OcrService::capture_screen_region(&app, region))
        .await
        .map_err(|error| AppError::InternalError {
            message: format!("screenshot crop task failed: {error}"),
        })?
}

/// 结束截图框选（选完或取消都调），放掉定格的画面。
#[tauri::command]
pub fn end_screenshot() -> Result<(), AppError> {
    OcrService::end_screenshot();
    Ok(())
}
