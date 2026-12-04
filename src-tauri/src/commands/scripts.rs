//! 脚本库 IPC 薄层（一 command 一函数，业务在 services/scripts 与 services/python_env）。

use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::domain::{
    AppEvent, ScriptChanged, ScriptCreate, ScriptDto, ScriptRunEnv, ScriptRunEvent,
    ScriptRunRecord, ScriptRunRequest, ScriptRunResult, ScriptSummary, ScriptUpdate,
    ScriptVenvSummary, ScriptsSettingsBundle, ScriptsSettingsSave,
};
use crate::errors::AppError;
use crate::infrastructure::events;
use crate::services::python_env::PythonEnv;
use crate::services::scripts::runner::OutputSink;
use crate::services::scripts::ScriptsService;
use crate::state::AppState;

#[tauri::command]
pub fn list_scripts(state: State<'_, AppState>) -> Result<Vec<ScriptSummary>, AppError> {
    ScriptsService::list(&state.db)
}

#[tauri::command]
pub fn get_script(state: State<'_, AppState>, id: i64) -> Result<ScriptDto, AppError> {
    ScriptsService::get(&state.db, id)
}

#[tauri::command]
pub fn create_script(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    payload: ScriptCreate,
) -> Result<ScriptDto, AppError> {
    let created = ScriptsService::create(&state.db, payload)?;
    notify_script_changed(&app, &window, created.id);
    Ok(created)
}

#[tauri::command]
pub async fn update_script(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    id: i64,
    payload: ScriptUpdate,
) -> Result<ScriptDto, AppError> {
    let updated = ScriptsService::update(&app, &state.db, id, payload)?;
    notify_script_changed(&app, &window, id);
    Ok(updated)
}

#[tauri::command]
pub fn delete_script(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    ScriptsService::delete(&state.db, id)?;
    notify_script_changed(&app, &window, id);
    Ok(())
}

#[tauri::command]
pub fn rename_script(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<ScriptDto, AppError> {
    let renamed = ScriptsService::rename(&state.db, id, name)?;
    notify_script_changed(&app, &window, id);
    Ok(renamed)
}

/// 脚本增删改后广播，供其他窗口刷新（origin = 发起变更的窗口）。
fn notify_script_changed(app: &AppHandle, window: &tauri::Window, script_id: i64) {
    events::emit(
        app,
        AppEvent::ScriptChanged,
        ScriptChanged {
            script_id,
            origin: window.label().to_string(),
        },
    );
}

/// 脚本的实际运行环境（与 run 同一条 cwd/venv 解析链）。
/// `ensure_cwd`：开终端前置 true——PTY 不接受不存在的目录，而 run 路径的建目录留在 run 内；
/// 只为显示生效环境（顶栏徽标）置 false，不产生磁盘副作用。
#[tauri::command]
pub fn resolve_script_env(
    app: AppHandle,
    state: State<'_, AppState>,
    script_id: i64,
    ensure_cwd: bool,
) -> Result<ScriptRunEnv, AppError> {
    let script = ScriptsService::get(&state.db, script_id)?;
    let target = ScriptsService::resolve_run_target(&app, &state.db, &script)?;
    if ensure_cwd {
        // 建不出来也不在这里报：随后的终端创建会以「目录不存在」给出明确错误
        let _ = std::fs::create_dir_all(&target.cwd);
    }
    Ok(ScriptRunEnv {
        cwd: target.cwd.to_string_lossy().into_owned(),
        venv_name: target.venv_effective,
    })
}

#[tauri::command]
pub fn get_scripts_settings(state: State<'_, AppState>) -> Result<ScriptsSettingsBundle, AppError> {
    ScriptsService::get_settings(&state.db)
}

#[tauri::command]
pub async fn save_scripts_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ScriptsSettingsSave,
) -> Result<(), AppError> {
    ScriptsService::save_settings(&app, &state.db, payload).await
}

/// 运行脚本：过程输出经 Channel 流式推给前端（只做预览），返回值是完整结果。
#[tauri::command]
pub async fn run_script(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ScriptRunRequest,
    on_event: Channel<ScriptRunEvent>,
) -> Result<ScriptRunResult, AppError> {
    let on_output: OutputSink = Arc::new(move |stream, data| {
        let _ = on_event.send(ScriptRunEvent {
            stream,
            data: data.to_string(),
        });
    });
    ScriptsService::run(&app, &state.db, payload, Some(on_output)).await
}

#[tauri::command]
pub fn cancel_script_run() -> Result<(), AppError> {
    ScriptsService::cancel_run();
    Ok(())
}

#[tauri::command]
pub fn list_script_runs(
    state: State<'_, AppState>,
    script_id: i64,
) -> Result<Vec<ScriptRunRecord>, AppError> {
    ScriptsService::list_runs(&state.db, script_id)
}

#[tauri::command]
pub fn delete_script_run(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    ScriptsService::delete_run(&state.db, id)
}

#[tauri::command]
pub fn clear_script_runs(state: State<'_, AppState>, script_id: i64) -> Result<(), AppError> {
    ScriptsService::clear_runs(&state.db, script_id)
}

#[tauri::command]
pub async fn create_scripts_venv(state: State<'_, AppState>) -> Result<(), AppError> {
    ScriptsService::create_venv(&state.db).await
}

#[tauri::command]
pub async fn create_script_venv(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<(), AppError> {
    ScriptsService::create_named_venv(&app, &state.db, &name).await
}

#[tauri::command]
pub async fn list_script_venvs(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<ScriptVenvSummary>, AppError> {
    PythonEnv::list_venvs(&app, &state.db).await
}

#[tauri::command]
pub async fn delete_script_venv(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<(), AppError> {
    ScriptsService::delete_venv(&app, &state.db, &name).await
}

#[tauri::command]
pub async fn format_script_code(
    app: AppHandle,
    state: State<'_, AppState>,
    code: String,
) -> Result<String, AppError> {
    ScriptsService::format_code(&app, &state.db, &code).await
}
