use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::errors::AppError;

pub fn app_data_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .app_data_dir()
        .map_err(|error| AppError::InternalError {
            message: format!("failed to resolve app data dir: {error}"),
        })
}

pub fn app_cache_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .app_cache_dir()
        .map_err(|error| AppError::InternalError {
            message: format!("failed to resolve app cache dir: {error}"),
        })
}

pub fn ocr_temp_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_cache_dir(app)?.join("ocr"))
}

/// 识别历史的原图与缩略图，每条记录各一个文件，随记录删除。
pub fn ocr_history_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_data_dir(app)?.join("ocr-history"))
}

pub fn scripts_run_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_cache_dir(app)?.join("scripts-run"))
}

/// 脚本和全局都没配 workspace 时的工作目录。
pub fn scripts_fallback_workspace(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(scripts_run_dir(app)?.join("default-workspace"))
}

/// 运行输出快照的根目录，每次运行一个子目录。
pub fn script_runs_output_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_cache_dir(app)?.join("script-runs"))
}

pub fn logs_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_data_dir(app)?.join("logs"))
}

pub fn log_file_path(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(logs_dir(app)?.join("app.log"))
}

pub fn ensure_dirs(app: &AppHandle) -> Result<(), AppError> {
    let data = app_data_dir(app)?;
    let logs = logs_dir(app)?;
    let ocr = ocr_temp_dir(app)?;
    let history = ocr_history_dir(app)?;
    let scripts = scripts_run_dir(app)?;
    let run_outputs = script_runs_output_dir(app)?;
    std::fs::create_dir_all(&data).map_err(|error| AppError::InternalError {
        message: format!("failed to create data dir: {error}"),
    })?;
    std::fs::create_dir_all(&logs).map_err(|error| AppError::InternalError {
        message: format!("failed to create logs dir: {error}"),
    })?;
    std::fs::create_dir_all(&ocr).map_err(|error| AppError::InternalError {
        message: format!("failed to create ocr temp dir: {error}"),
    })?;
    std::fs::create_dir_all(&history).map_err(|error| AppError::InternalError {
        message: format!("failed to create ocr history dir: {error}"),
    })?;
    std::fs::create_dir_all(&scripts).map_err(|error| AppError::InternalError {
        message: format!("failed to create scripts run dir: {error}"),
    })?;
    std::fs::create_dir_all(&run_outputs).map_err(|error| AppError::InternalError {
        message: format!("failed to create script run output dir: {error}"),
    })?;
    Ok(())
}
