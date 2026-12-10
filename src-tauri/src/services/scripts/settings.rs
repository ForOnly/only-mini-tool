//! `scripts.*` 设置：bundle 读写与保存前探测。

use std::collections::HashMap;

use tauri::AppHandle;

use crate::domain::{
    ScriptsSettingsBundle, ScriptsSettingsSave, DEFAULT_SCRIPTS_ENV_JSON,
    DEFAULT_SCRIPTS_ENV_PREFIX, DEFAULT_SCRIPTS_PYTHON_PATH, SETTING_SCRIPTS_DEFAULT_WORKSPACE,
    SETTING_SCRIPTS_ENV_JSON, SETTING_SCRIPTS_ENV_PREFIX, SETTING_SCRIPTS_PYTHON_PATH,
    SETTING_SCRIPTS_VENV,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::venvs_dir;
use crate::services::python_env::PythonEnv;
use crate::services::settings_service::SettingsService;

use super::{validate, ScriptsService};

impl ScriptsService {
    pub fn get_settings(db: &Database) -> Result<ScriptsSettingsBundle, AppError> {
        let python_path = SettingsService::get(db, SETTING_SCRIPTS_PYTHON_PATH)?
            .unwrap_or_else(|| DEFAULT_SCRIPTS_PYTHON_PATH.to_string());
        let default_workspace =
            SettingsService::get(db, SETTING_SCRIPTS_DEFAULT_WORKSPACE)?.unwrap_or_default();
        let env_prefix = SettingsService::get(db, SETTING_SCRIPTS_ENV_PREFIX)?
            .unwrap_or_else(|| DEFAULT_SCRIPTS_ENV_PREFIX.to_string());
        let venv = SettingsService::get(db, SETTING_SCRIPTS_VENV)?.unwrap_or_default();
        let env_raw = SettingsService::get(db, SETTING_SCRIPTS_ENV_JSON)?
            .unwrap_or_else(|| DEFAULT_SCRIPTS_ENV_JSON.to_string());
        let env: HashMap<String, String> = serde_json::from_str(&env_raw)
            .map_err(|e| AppError::coded("scripts.env_json_invalid", e.to_string()))?;
        Ok(ScriptsSettingsBundle {
            python_path,
            default_workspace,
            env_prefix,
            venv,
            env,
        })
    }

    pub async fn save_settings(
        app: &AppHandle,
        db: &Database,
        payload: ScriptsSettingsSave,
    ) -> Result<(), AppError> {
        let python = payload.python_path.trim();
        if python.is_empty() {
            return Err(AppError::coded("scripts.python_path_required", ""));
        }
        let env_prefix = validate::validate_env_prefix(&payload.env_prefix)?;
        let default_workspace = validate::validate_workspace(&payload.default_workspace)?;
        // 全局启用 venv：仅校验名称合法（不校验存在性——运行时解析容错回落）
        let venv = payload.venv.trim();
        if !venv.is_empty() {
            PythonEnv::validate_venv_name(venv)?;
        }
        // 保存前以最严苛场景（命名 venv 创建 cwd = venvs 目录）探测 python 可用性：
        // mise/pyenv shim 按目录解析，workspace 能跑不代表 venvs 目录能跑
        PythonEnv::probe_python(python, &venvs_dir(app)?).await?;

        let env_json =
            serde_json::to_string(&payload.env).map_err(|e| AppError::InternalError {
                message: format!("serialize scripts.env: {e}"),
            })?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_PYTHON_PATH, python)?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_DEFAULT_WORKSPACE, &default_workspace)?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_ENV_PREFIX, &env_prefix)?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_VENV, venv)?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_ENV_JSON, &env_json)?;
        Ok(())
    }
}
