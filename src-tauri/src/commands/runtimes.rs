//! 运行时 IPC 薄层（一 command 一函数，业务在 services/runtimes）。

use tauri::{AppHandle, State};

use crate::domain::{split_args, DetectedProgram, DetectedSave, RuntimeDto, RuntimeSave};
use crate::errors::AppError;
use crate::services::runtimes::RuntimeService;
use crate::state::AppState;

#[tauri::command]
pub fn list_runtimes(state: State<'_, AppState>) -> Result<Vec<RuntimeDto>, AppError> {
    RuntimeService::list(&state.db)
}

#[tauri::command]
pub fn create_runtime(
    state: State<'_, AppState>,
    payload: RuntimeSave,
) -> Result<RuntimeDto, AppError> {
    RuntimeService::create(&state.db, payload)
}

#[tauri::command]
pub fn update_runtime(
    state: State<'_, AppState>,
    id: i64,
    payload: RuntimeSave,
) -> Result<RuntimeDto, AppError> {
    RuntimeService::update(&state.db, id, payload)
}

#[tauri::command]
pub fn set_default_runtime(state: State<'_, AppState>, id: i64) -> Result<RuntimeDto, AppError> {
    RuntimeService::set_default(&state.db, id)
}

#[tauri::command]
pub fn delete_runtime(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    RuntimeService::delete(&state.db, id)
}

/// 测试运行时：表单还没保存时也能测，所以收语言、程序和前缀参数，不靠运行时 id 取值。
/// `runtime_id` 有值时（列表里的「测试」）结果记在那条运行时上。
#[tauri::command]
pub async fn probe_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    language_id: String,
    program: String,
    args: String,
    runtime_id: Option<i64>,
) -> Result<String, AppError> {
    let args = split_args(&args)?;
    RuntimeService::test(&app, &state.db, runtime_id, &language_id, &program, &args).await
}

/// 在这台机器上找各语言的可执行文件，逐个用探测脚本试一遍。登记与否由界面勾选后再调
/// `register_detected_runtimes`。
#[tauri::command]
pub async fn detect_runtimes(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<DetectedProgram>, AppError> {
    RuntimeService::detect(&app, &state.db).await
}

#[tauri::command]
pub fn register_detected_runtimes(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<DetectedSave>,
) -> Result<Vec<RuntimeDto>, AppError> {
    RuntimeService::register_detected(Some(&app), &state.db, &items)
}
