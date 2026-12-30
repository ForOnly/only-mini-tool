//! 脚本库 IPC 薄层（一 command 一函数，业务在 services/scripts）。

use std::path::Path;
use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::domain::{
    AppEvent, ScriptChanged, ScriptCreate, ScriptDto, ScriptRunEnv, ScriptRunEvent,
    ScriptRunOutput, ScriptRunRecord, ScriptRunRequest, ScriptRunResult, ScriptSummary,
    ScriptUpdate, ScriptsSettingsBundle, ScriptsSettingsSave,
};
use crate::errors::AppError;
use crate::infrastructure::events;
use crate::infrastructure::filesystem::{script_runs_output_dir, scripts_fallback_workspace};
use crate::services::scripts::runner::OutputSink;
use crate::services::scripts::{snapshot, ScriptsService};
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
pub fn update_script(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    id: i64,
    payload: ScriptUpdate,
) -> Result<ScriptDto, AppError> {
    let updated = ScriptsService::update(&state.db, id, payload)?;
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
    let run_ids = ScriptsService::delete(&state.db, id)?;
    let root = script_runs_output_dir(&app)?;
    for run_id in run_ids {
        let _ = snapshot::remove(&root, &run_id);
    }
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

#[tauri::command]
pub fn set_script_pinned(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    id: i64,
    pinned: bool,
) -> Result<ScriptDto, AppError> {
    let updated = ScriptsService::set_pinned(&state.db, id, pinned)?;
    notify_script_changed(&app, &window, id);
    Ok(updated)
}

#[tauri::command]
pub fn duplicate_script(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    id: i64,
) -> Result<ScriptDto, AppError> {
    let created = ScriptsService::duplicate(&state.db, id)?;
    notify_script_changed(&app, &window, created.id);
    Ok(created)
}

/// `include_env`：是否把环境变量写进包（里面可能有密钥，由用户在导出时决定）。
#[tauri::command]
pub fn export_script(
    state: State<'_, AppState>,
    id: i64,
    path: String,
    include_env: bool,
) -> Result<(), AppError> {
    ScriptsService::export_package(&state.db, id, Path::new(&path), include_env)
}

/// `language_id`：代码文件的扩展名认不出语言时，由用户指定按哪种语言建。
#[tauri::command]
pub fn import_script_file(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    path: String,
    language_id: Option<String>,
) -> Result<ScriptDto, AppError> {
    let created = ScriptsService::import_file(&state.db, Path::new(&path), language_id.as_deref())?;
    notify_script_changed(&app, &window, created.id);
    Ok(created)
}

/// 粘贴导入：`content` 是脚本包 JSON 的正文（不落文件），校验与 `.json` 文件导入同一条路。
#[tauri::command]
pub fn import_script_content(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, AppState>,
    content: String,
) -> Result<ScriptDto, AppError> {
    let created = ScriptsService::import_text(&state.db, &content)?;
    notify_script_changed(&app, &window, created.id);
    Ok(created)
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

/// 脚本的实际运行环境（与 run 同一条 cwd / 运行时解析链）。
/// 没有可用运行时不报错：顶栏据此显示「未配置运行时」，点运行才报。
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
    let target =
        ScriptsService::resolve_run_target(&state.db, &script, scripts_fallback_workspace(&app)?)?;
    if ensure_cwd {
        // 建不出来也不在这里报：随后的终端创建会以「目录不存在」给出明确错误
        let _ = std::fs::create_dir_all(&target.cwd);
    }
    Ok(ScriptRunEnv {
        cwd: target.cwd.to_string_lossy().into_owned(),
        runtime_id: target.runtime.as_ref().map(|runtime| runtime.id),
        runtime_name: target.runtime.map(|runtime| runtime.name),
    })
}

#[tauri::command]
pub fn get_scripts_settings(state: State<'_, AppState>) -> Result<ScriptsSettingsBundle, AppError> {
    ScriptsService::get_settings(&state.db)
}

#[tauri::command]
pub fn save_scripts_settings(
    state: State<'_, AppState>,
    payload: ScriptsSettingsSave,
) -> Result<(), AppError> {
    ScriptsService::save_settings(&state.db, payload)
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
pub fn cancel_script_run(script_id: i64) -> Result<(), AppError> {
    ScriptsService::cancel_run(script_id);
    Ok(())
}

#[tauri::command]
pub fn list_script_runs(
    app: AppHandle,
    state: State<'_, AppState>,
    script_id: i64,
) -> Result<Vec<ScriptRunRecord>, AppError> {
    ScriptsService::list_runs(&app, &state.db, script_id)
}

#[tauri::command]
pub fn get_script_run_output(app: AppHandle, run_id: String) -> Result<ScriptRunOutput, AppError> {
    ScriptsService::run_output(&app, &run_id)
}

#[tauri::command]
pub fn delete_script_run(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    ScriptsService::delete_run(&app, &state.db, id)
}

#[tauri::command]
pub fn clear_script_runs(
    app: AppHandle,
    state: State<'_, AppState>,
    script_id: i64,
) -> Result<(), AppError> {
    ScriptsService::clear_runs(&app, &state.db, script_id)
}

/// 格式化编辑器里的未保存代码：用这个脚本实际生效的运行时跑格式化器。
#[tauri::command]
pub async fn format_script_code(
    app: AppHandle,
    state: State<'_, AppState>,
    script_id: i64,
    code: String,
) -> Result<String, AppError> {
    ScriptsService::format_code(&app, &state.db, script_id, &code).await
}
