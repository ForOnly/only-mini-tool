//! 脚本增删改查：名称、schema、venv 绑定的校验在此，SQL 在 repository。

use tauri::AppHandle;

use crate::domain::{ScriptCreate, ScriptDto, ScriptSummary, ScriptUpdate};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::repository::script_runs::ScriptRunsRepo;
use crate::repository::scripts::ScriptsRepo;
use crate::services::python_env::PythonEnv;

use super::{validate, ScriptsService};

impl ScriptsService {
    pub fn list(db: &Database) -> Result<Vec<ScriptSummary>, AppError> {
        db.with_conn(ScriptsRepo::list)
    }

    pub fn get(db: &Database, id: i64) -> Result<ScriptDto, AppError> {
        db.with_conn(|conn| ScriptsRepo::get(conn, id))
    }

    pub fn create(db: &Database, mut payload: ScriptCreate) -> Result<ScriptDto, AppError> {
        payload.name = validate::validate_name(&payload.name)?;
        payload.description = payload.description.trim().to_string();
        db.with_conn(|conn| ScriptsRepo::create(conn, &payload))
    }

    pub fn update(
        app: &AppHandle,
        db: &Database,
        id: i64,
        mut payload: ScriptUpdate,
    ) -> Result<ScriptDto, AppError> {
        payload.name = validate::validate_name(&payload.name)?;
        payload.description = payload.description.trim().to_string();
        // key 去首尾空白后再校验：参数值按 key 取，带着空白前后端对不上
        for def in &mut payload.params_schema {
            def.key = def.key.trim().to_string();
        }
        validate::validate_params_schema(&payload.params_schema)?;
        let workspace =
            validate::validate_workspace(payload.workspace_path.as_deref().unwrap_or(""))?;
        payload.workspace_path = (!workspace.is_empty()).then_some(workspace);
        // venv 绑定：非空须存在（`.venv` = 默认 workspace；命名 = venvs/<name>）
        if let Some(venv) = payload
            .venv_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let name = PythonEnv::normalize_venv_ref(venv)?;
            PythonEnv::require_venv_root(app, db, &name)?;
            payload.venv_name = Some(name);
        }
        db.with_conn(|conn| ScriptsRepo::update(conn, id, &payload))
    }

    /// 删除脚本，连同它的运行历史（同一事务）。
    pub fn delete(db: &Database, id: i64) -> Result<(), AppError> {
        db.with_tx(|conn| {
            ScriptsRepo::delete(conn, id)?;
            ScriptRunsRepo::clear(conn, id)
        })
    }

    pub fn rename(db: &Database, id: i64, name: String) -> Result<ScriptDto, AppError> {
        let name = validate::validate_name(&name)?;
        db.with_conn(|conn| ScriptsRepo::rename(conn, id, &name))
    }
}
