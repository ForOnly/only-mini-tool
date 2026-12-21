//! `scripts.*` 设置：bundle 读写。workspace、参数 env 前缀、全局 env、默认超时、
//! 是否保存输出快照；解释器属于运行时，语言属于语言定义，都不在这里。

use std::collections::HashMap;

use crate::domain::{
    is_truthy, ScriptsSettingsBundle, ScriptsSettingsSave, DEFAULT_SCRIPTS_ENV_JSON,
    DEFAULT_SCRIPTS_ENV_PREFIX, DEFAULT_SCRIPTS_TIMEOUT_MS, SETTING_SCRIPTS_DEFAULT_WORKSPACE,
    SETTING_SCRIPTS_ENV_JSON, SETTING_SCRIPTS_ENV_PREFIX, SETTING_SCRIPTS_SAVE_OUTPUT,
    SETTING_SCRIPTS_TIMEOUT_MS,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::services::settings_service::SettingsService;

use super::{validate, ScriptsService};

impl ScriptsService {
    pub fn get_settings(db: &Database) -> Result<ScriptsSettingsBundle, AppError> {
        let default_workspace =
            SettingsService::get(db, SETTING_SCRIPTS_DEFAULT_WORKSPACE)?.unwrap_or_default();
        let env_prefix = SettingsService::get(db, SETTING_SCRIPTS_ENV_PREFIX)?
            .unwrap_or_else(|| DEFAULT_SCRIPTS_ENV_PREFIX.to_string());
        let env_raw = SettingsService::get(db, SETTING_SCRIPTS_ENV_JSON)?
            .unwrap_or_else(|| DEFAULT_SCRIPTS_ENV_JSON.to_string());
        let env: HashMap<String, String> = serde_json::from_str(&env_raw)
            .map_err(|e| AppError::coded("scripts.env_json_invalid", e.to_string()))?;
        let timeout_ms = SettingsService::get(db, SETTING_SCRIPTS_TIMEOUT_MS)?
            .and_then(|raw| raw.trim().parse::<i64>().ok())
            .unwrap_or(DEFAULT_SCRIPTS_TIMEOUT_MS);
        // 缺键按默认开：设置里存的是 "true" / "false"
        let save_output = SettingsService::get(db, SETTING_SCRIPTS_SAVE_OUTPUT)?
            .as_deref()
            .map(is_truthy)
            .unwrap_or(true);
        Ok(ScriptsSettingsBundle {
            default_workspace,
            env_prefix,
            env,
            timeout_ms,
            save_output,
        })
    }

    pub fn save_settings(db: &Database, payload: ScriptsSettingsSave) -> Result<(), AppError> {
        let env_prefix = validate::validate_env_prefix(&payload.env_prefix)?;
        let default_workspace = validate::validate_workspace(&payload.default_workspace)?;
        let timeout_ms = validate::validate_timeout_ms(payload.timeout_ms)?;
        let env_json =
            serde_json::to_string(&payload.env).map_err(|e| AppError::InternalError {
                message: format!("serialize scripts.env: {e}"),
            })?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_DEFAULT_WORKSPACE, &default_workspace)?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_ENV_PREFIX, &env_prefix)?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_ENV_JSON, &env_json)?;
        SettingsService::set_raw(db, SETTING_SCRIPTS_TIMEOUT_MS, &timeout_ms.to_string())?;
        SettingsService::set_raw(
            db,
            SETTING_SCRIPTS_SAVE_OUTPUT,
            if payload.save_output { "true" } else { "false" },
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn bundle(timeout_ms: i64, save_output: bool) -> ScriptsSettingsSave {
        ScriptsSettingsSave {
            default_workspace: String::new(),
            env_prefix: "PARAM_".into(),
            env: HashMap::new(),
            timeout_ms,
            save_output,
        }
    }

    #[test]
    fn timeout_and_save_output_roundtrip_through_the_bundle() {
        let dir = TempDir::new("scripts-settings");
        let db = Database::in_memory(dir.path()).expect("in-memory db");

        // 没种过默认值也能读：超时回落到 300 秒，保存输出默认开
        let defaults = ScriptsService::get_settings(&db).expect("defaults");
        assert_eq!(defaults.timeout_ms, DEFAULT_SCRIPTS_TIMEOUT_MS);
        assert!(defaults.save_output);

        ScriptsService::save_settings(&db, bundle(1_500, false)).expect("save");
        let saved = ScriptsService::get_settings(&db).expect("read back");
        assert_eq!(saved.timeout_ms, 1_500);
        assert!(!saved.save_output);

        let err = ScriptsService::save_settings(&db, bundle(0, true)).expect_err("zero timeout");
        assert!(matches!(
            err,
            AppError::Coded {
                code: "scripts.timeout_invalid",
                ..
            }
        ));
        // 被拒的保存不落盘
        assert_eq!(
            ScriptsService::get_settings(&db)
                .expect("unchanged")
                .timeout_ms,
            1_500
        );
    }
}
