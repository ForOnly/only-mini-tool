//! 语言定义 IPC 薄层（一 command 一函数，业务在 services/languages）。

use std::path::Path;

use tauri::State;

use crate::domain::LanguageDef;
use crate::errors::AppError;
use crate::services::languages::LanguageService;
use crate::state::AppState;

#[tauri::command]
pub fn list_languages(state: State<'_, AppState>) -> Result<Vec<LanguageDef>, AppError> {
    LanguageService::list(&state.db)
}

#[tauri::command]
pub fn create_language(
    state: State<'_, AppState>,
    payload: LanguageDef,
) -> Result<LanguageDef, AppError> {
    LanguageService::create(&state.db, payload)
}

#[tauri::command]
pub fn update_language(
    state: State<'_, AppState>,
    id: String,
    payload: LanguageDef,
) -> Result<LanguageDef, AppError> {
    LanguageService::update(&state.db, &id, payload)
}

#[tauri::command]
pub fn delete_language(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    LanguageService::delete(&state.db, &id)
}

#[tauri::command]
pub fn reset_language(state: State<'_, AppState>, id: String) -> Result<LanguageDef, AppError> {
    LanguageService::reset(&state.db, &id)
}

#[tauri::command]
pub fn export_language(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<(), AppError> {
    LanguageService::export_file(&state.db, &id, Path::new(&path))
}

/// `overwrite`：标识已存在时是否覆盖。界面先拿 `scripts.language_id_exists` 问过用户再传 true。
#[tauri::command]
pub fn import_language_file(
    state: State<'_, AppState>,
    path: String,
    overwrite: bool,
) -> Result<LanguageDef, AppError> {
    LanguageService::import_file(&state.db, Path::new(&path), overwrite)
}
