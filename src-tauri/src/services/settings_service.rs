use crate::domain::{
    normalize_hotkey, parse_inspector_placement, CloseBehavior, UiTheme,
    DEFAULT_APP_HOTKEY_LAUNCHER, DEFAULT_APP_HOTKEY_SCREENSHOT, DEFAULT_OCR_ACTIVE_ENGINE,
    DEFAULT_OCR_HISTORY_DAYS, DEFAULT_OCR_HISTORY_LIMIT, DEFAULT_OCR_INSPECTOR_PLACEMENT,
    DEFAULT_OCR_TIMEOUT_MS, DEFAULT_SCRIPTS_ENV_JSON, DEFAULT_SCRIPTS_SAVE_OUTPUT,
    DEFAULT_SCRIPTS_TIMEOUT_MS, LOCALES, MAX_OCR_HISTORY_DAYS, MAX_OCR_HISTORY_LIMIT,
    OCR_ENGINE_KEY_PREFIX, OCR_SETTINGS_VERSION, SETTING_APP_AUTOSTART, SETTING_APP_CLOSE_BEHAVIOR,
    SETTING_APP_HOTKEY_LAUNCHER, SETTING_APP_HOTKEY_SCREENSHOT, SETTING_APP_NOTIFY_ENABLED,
    SETTING_APP_NOTIFY_OCR, SETTING_APP_NOTIFY_SCRIPT, SETTING_APP_NOTIFY_UPDATE,
    SETTING_APP_SHOW_WINDOW_NEXT_START, SETTING_DEBUG_ENABLED, SETTING_OCR_ACTIVE_ENGINE,
    SETTING_OCR_HISTORY_DAYS, SETTING_OCR_HISTORY_ENABLED, SETTING_OCR_HISTORY_LIMIT,
    SETTING_OCR_INSPECTOR_PLACEMENT, SETTING_OCR_SCREENSHOT_COPY, SETTING_OCR_SECRETS_WIPED,
    SETTING_OCR_SETTINGS_VERSION, SETTING_OCR_TIMEOUT_MS, SETTING_SCRIPTS_DEFAULT_WORKSPACE,
    SETTING_SCRIPTS_ENV_JSON, SETTING_SCRIPTS_SAVE_OUTPUT, SETTING_SCRIPTS_TIMEOUT_MS,
    SETTING_UI_LOCALE, SETTING_UI_THEME,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::repository::scripts::ScriptsRepo;
use crate::repository::settings::SettingsRepo;
use crate::services::ocr::{wipe_engine_secrets_on_schema_reset, OcrRegistry};

pub struct SettingsService;

impl SettingsService {
    pub fn ensure_defaults(db: &Database) -> Result<(), AppError> {
        let wiped_ocr = db.with_conn(|conn| {
            if SettingsRepo::get(conn, SETTING_UI_THEME)?.is_none() {
                SettingsRepo::set(conn, SETTING_UI_THEME, UiTheme::System.as_str())?;
            }
            if SettingsRepo::get(conn, SETTING_DEBUG_ENABLED)?.is_none() {
                SettingsRepo::set(conn, SETTING_DEBUG_ENABLED, "false")?;
            }

            let version_raw = SettingsRepo::get(conn, SETTING_OCR_SETTINGS_VERSION)?;
            let version_ok = version_raw.as_deref().and_then(|v| v.parse::<u32>().ok())
                == Some(OCR_SETTINGS_VERSION);
            if !version_ok {
                SettingsRepo::delete_prefix(conn, "ocr.")?;
                SettingsRepo::set(
                    conn,
                    SETTING_OCR_SETTINGS_VERSION,
                    &OCR_SETTINGS_VERSION.to_string(),
                )?;
                SettingsRepo::set(conn, SETTING_OCR_ACTIVE_ENGINE, DEFAULT_OCR_ACTIVE_ENGINE)?;
                SettingsRepo::set(
                    conn,
                    SETTING_OCR_TIMEOUT_MS,
                    &DEFAULT_OCR_TIMEOUT_MS.to_string(),
                )?;
                SettingsRepo::set(
                    conn,
                    SETTING_OCR_INSPECTOR_PLACEMENT,
                    DEFAULT_OCR_INSPECTOR_PLACEMENT,
                )?;
            } else if SettingsRepo::get(conn, SETTING_OCR_INSPECTOR_PLACEMENT)?.is_none() {
                // 旧库缺键时补默认，不 wipe
                SettingsRepo::set(
                    conn,
                    SETTING_OCR_INSPECTOR_PLACEMENT,
                    DEFAULT_OCR_INSPECTOR_PLACEMENT,
                )?;
            }
            if SettingsRepo::get(conn, SETTING_OCR_HISTORY_ENABLED)?.is_none() {
                SettingsRepo::set(conn, SETTING_OCR_HISTORY_ENABLED, "true")?;
            }
            if SettingsRepo::get(conn, SETTING_OCR_HISTORY_LIMIT)?.is_none() {
                SettingsRepo::set(
                    conn,
                    SETTING_OCR_HISTORY_LIMIT,
                    &DEFAULT_OCR_HISTORY_LIMIT.to_string(),
                )?;
            }
            if SettingsRepo::get(conn, SETTING_OCR_HISTORY_DAYS)?.is_none() {
                SettingsRepo::set(
                    conn,
                    SETTING_OCR_HISTORY_DAYS,
                    &DEFAULT_OCR_HISTORY_DAYS.to_string(),
                )?;
            }
            if SettingsRepo::get(conn, SETTING_OCR_SCREENSHOT_COPY)?.is_none() {
                SettingsRepo::set(conn, SETTING_OCR_SCREENSHOT_COPY, "true")?;
            }

            if SettingsRepo::get(conn, SETTING_SCRIPTS_DEFAULT_WORKSPACE)?.is_none() {
                SettingsRepo::set(conn, SETTING_SCRIPTS_DEFAULT_WORKSPACE, "")?;
            }
            if SettingsRepo::get(conn, SETTING_SCRIPTS_ENV_JSON)?.is_none() {
                SettingsRepo::set(conn, SETTING_SCRIPTS_ENV_JSON, DEFAULT_SCRIPTS_ENV_JSON)?;
            }
            if SettingsRepo::get(conn, SETTING_SCRIPTS_TIMEOUT_MS)?.is_none() {
                SettingsRepo::set(
                    conn,
                    SETTING_SCRIPTS_TIMEOUT_MS,
                    &DEFAULT_SCRIPTS_TIMEOUT_MS.to_string(),
                )?;
            }
            if SettingsRepo::get(conn, SETTING_SCRIPTS_SAVE_OUTPUT)?.is_none() {
                SettingsRepo::set(
                    conn,
                    SETTING_SCRIPTS_SAVE_OUTPUT,
                    DEFAULT_SCRIPTS_SAVE_OUTPUT,
                )?;
            }

            if SettingsRepo::get(conn, SETTING_UI_LOCALE)?.is_none() {
                SettingsRepo::set(conn, SETTING_UI_LOCALE, "system")?;
            }
            if SettingsRepo::get(conn, SETTING_APP_CLOSE_BEHAVIOR)?.is_none() {
                SettingsRepo::set(
                    conn,
                    SETTING_APP_CLOSE_BEHAVIOR,
                    CloseBehavior::Tray.as_str(),
                )?;
            }
            // 开机自启（`app.autostart`）不在这里补：没写过时按是否安装版取默认，由启动装配对齐
            for key in [
                SETTING_APP_NOTIFY_ENABLED,
                SETTING_APP_NOTIFY_SCRIPT,
                SETTING_APP_NOTIFY_OCR,
                SETTING_APP_NOTIFY_UPDATE,
            ] {
                if SettingsRepo::get(conn, key)?.is_none() {
                    SettingsRepo::set(conn, key, "true")?;
                }
            }
            if SettingsRepo::get(conn, SETTING_APP_HOTKEY_LAUNCHER)?.is_none() {
                SettingsRepo::set(
                    conn,
                    SETTING_APP_HOTKEY_LAUNCHER,
                    DEFAULT_APP_HOTKEY_LAUNCHER,
                )?;
            }
            if SettingsRepo::get(conn, SETTING_APP_HOTKEY_SCREENSHOT)?.is_none() {
                SettingsRepo::set(
                    conn,
                    SETTING_APP_HOTKEY_SCREENSHOT,
                    DEFAULT_APP_HOTKEY_SCREENSHOT,
                )?;
            }

            // schema 升级时整段 ocr.* 重来过：调用方据此同步清 keyring
            Ok(!version_ok)
        })?;

        // schema 升级须同步清 keyring，避免旧密钥仍可用于识别。标记要在清成功之后才写：
        // 凭据库可能整体不可用（服务停了、组策略禁用），失败只记 warn 不挡启动——
        // 版本号已经提交，没标记下次启动会再清一次，残留的旧密钥才不会搬回来
        let secrets_wiped = db
            .with_conn(|conn| SettingsRepo::get(conn, SETTING_OCR_SECRETS_WIPED))?
            .is_some();
        if wiped_ocr || !secrets_wiped {
            match wipe_engine_secrets_on_schema_reset() {
                Ok(()) => SettingsService::set_raw(db, SETTING_OCR_SECRETS_WIPED, "true")?,
                Err(error) => {
                    tracing::warn!("[ocr] wipe legacy secrets on schema reset failed: {error}")
                }
            }
        }
        Ok(())
    }

    pub fn get(db: &Database, key: &str) -> Result<Option<String>, AppError> {
        db.with_conn(|conn| SettingsRepo::get(conn, key))
    }

    /// 写入任意 settings 键（含 `ocr.engine.*`）；供 OCR bundle save 使用。
    pub fn set_raw(db: &Database, key: &str, value: &str) -> Result<(), AppError> {
        db.with_conn(|conn| SettingsRepo::set(conn, key, value))
    }

    pub fn set(db: &Database, key: &str, value: &str) -> Result<(), AppError> {
        if key == SETTING_OCR_SETTINGS_VERSION || key.starts_with(OCR_ENGINE_KEY_PREFIX) {
            return Err(AppError::ValidationError {
                message: format!("key must be written via OCR settings bundle: {key}"),
            });
        }
        if key.starts_with("scripts.") {
            return Err(AppError::ValidationError {
                message: format!("key must be written via scripts settings bundle: {key}"),
            });
        }
        if key == SETTING_APP_AUTOSTART {
            return Err(AppError::ValidationError {
                message: format!("key must be written via set_autostart: {key}"),
            });
        }
        if key == SETTING_UI_LOCALE && value != "system" && !LOCALES.contains(&value) {
            return Err(AppError::ValidationError {
                message: format!("invalid ui.locale: {value}"),
            });
        }
        if key == SETTING_APP_CLOSE_BEHAVIOR && CloseBehavior::parse(value).is_none() {
            return Err(AppError::ValidationError {
                message: format!("invalid app.close_behavior: {value}"),
            });
        }
        if [
            SETTING_APP_NOTIFY_ENABLED,
            SETTING_APP_NOTIFY_SCRIPT,
            SETTING_APP_NOTIFY_OCR,
            SETTING_APP_NOTIFY_UPDATE,
            SETTING_APP_SHOW_WINDOW_NEXT_START,
            SETTING_OCR_HISTORY_ENABLED,
            SETTING_OCR_SCREENSHOT_COPY,
        ]
        .contains(&key)
            && value != "true"
            && value != "false"
        {
            return Err(AppError::ValidationError {
                message: format!("invalid {key}: {value}"),
            });
        }
        for (limit_key, max) in [
            (SETTING_OCR_HISTORY_LIMIT, MAX_OCR_HISTORY_LIMIT),
            (SETTING_OCR_HISTORY_DAYS, MAX_OCR_HISTORY_DAYS),
        ] {
            if key == limit_key {
                let parsed: u32 = value.parse().map_err(|_| AppError::ValidationError {
                    message: format!("invalid {key}: {value}"),
                })?;
                if parsed > max {
                    return Err(AppError::ValidationError {
                        message: format!("{key} must be <= {max}"),
                    });
                }
            }
        }
        if key == SETTING_APP_HOTKEY_LAUNCHER || key == SETTING_APP_HOTKEY_SCREENSHOT {
            // 空串 = 不绑定；存规范写法，和别的快捷键比对时才对得上
            let canonical = if value.trim().is_empty() {
                String::new()
            } else {
                normalize_hotkey(value)?
            };
            if !canonical.is_empty() {
                // 应用自己的两个快捷键不能互撞
                let other_app_hotkey = if key == SETTING_APP_HOTKEY_LAUNCHER {
                    SETTING_APP_HOTKEY_SCREENSHOT
                } else {
                    SETTING_APP_HOTKEY_LAUNCHER
                };
                if Self::get(db, other_app_hotkey)?.as_deref() == Some(canonical.as_str()) {
                    return Err(AppError::coded(
                        if key == SETTING_APP_HOTKEY_LAUNCHER {
                            "app.hotkey_reserved_screenshot"
                        } else {
                            "app.hotkey_reserved_launcher"
                        },
                        canonical,
                    ));
                }
                let bound =
                    db.with_conn(|conn| ScriptsRepo::hotkey_owner(conn, &canonical, None))?;
                if let Some(name) = bound {
                    return Err(AppError::coded("app.hotkey_taken", name));
                }
            }
            return Self::set_raw(db, key, &canonical);
        }
        if key == SETTING_UI_THEME {
            UiTheme::parse(value).ok_or_else(|| AppError::ValidationError {
                message: format!("invalid ui.theme: {value}"),
            })?;
        }
        if key == SETTING_DEBUG_ENABLED && value != "true" && value != "false" {
            return Err(AppError::ValidationError {
                message: format!("invalid app.debug_enabled: {value}"),
            });
        }
        if key == SETTING_OCR_TIMEOUT_MS {
            let ms: u64 = value.parse().map_err(|_| AppError::ValidationError {
                message: format!("invalid ocr.timeout_ms: {value}"),
            })?;
            if ms == 0 {
                return Err(AppError::ValidationError {
                    message: "ocr.timeout_ms must be > 0".into(),
                });
            }
        }
        if key == SETTING_OCR_ACTIVE_ENGINE && !OcrRegistry::global().is_known(value.trim()) {
            return Err(AppError::ValidationError {
                message: format!("invalid ocr.active_engine: {value}"),
            });
        }
        if key == SETTING_OCR_INSPECTOR_PLACEMENT {
            parse_inspector_placement(value).ok_or_else(|| AppError::ValidationError {
                message: format!("invalid ocr.inspector_placement: {value}"),
            })?;
        }
        Self::set_raw(db, key, value)
    }

    pub fn get_ui_theme(db: &Database) -> Result<UiTheme, AppError> {
        let raw = Self::get(db, SETTING_UI_THEME)?;
        Ok(raw
            .as_deref()
            .and_then(UiTheme::parse)
            .unwrap_or(UiTheme::System))
    }

    /// 用户有没有写过开机自启；没写过时由调用方按是否安装版取默认
    pub fn get_autostart(db: &Database) -> Result<Option<bool>, AppError> {
        let raw = Self::get(db, SETTING_APP_AUTOSTART)?;
        Ok(raw.and_then(|v| match v.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }))
    }

    pub fn is_debug_enabled(db: &Database) -> Result<bool, AppError> {
        Ok(Self::get(db, SETTING_DEBUG_ENABLED)?.as_deref() == Some("true"))
    }

    pub fn ocr_timeout_ms(db: &Database) -> Result<u64, AppError> {
        let raw = Self::get(db, SETTING_OCR_TIMEOUT_MS)?;
        Ok(raw
            .as_deref()
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_OCR_TIMEOUT_MS)
            .max(1))
    }

    /// 历史保留条数上限；0 = 不限
    pub fn ocr_history_limit(db: &Database) -> Result<u32, AppError> {
        Self::bounded_u32(db, SETTING_OCR_HISTORY_LIMIT, DEFAULT_OCR_HISTORY_LIMIT)
    }

    /// 历史保留天数上限；0 = 不限
    pub fn ocr_history_days(db: &Database) -> Result<u32, AppError> {
        Self::bounded_u32(db, SETTING_OCR_HISTORY_DAYS, DEFAULT_OCR_HISTORY_DAYS)
    }

    /// 值在写入时已校验过；库里是坏的（手工改过）时取默认。
    fn bounded_u32(db: &Database, key: &str, default: u32) -> Result<u32, AppError> {
        let raw = Self::get(db, key)?;
        Ok(raw
            .as_deref()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::domain::{ScriptCreate, ScriptUpdate};
    use crate::services::scripts::ScriptsService;
    use crate::test_support::{init_secret_store, TempDir};

    fn db() -> (TempDir, Database) {
        let dir = TempDir::new("settings-service");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        init_secret_store();
        SettingsService::ensure_defaults(&db).expect("defaults");
        (dir, db)
    }

    fn code_of<T: std::fmt::Debug>(result: Result<T, AppError>) -> &'static str {
        match result.expect_err("must be rejected") {
            AppError::Coded { code, .. } => code,
            AppError::ValidationError { .. } => "validation_error",
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn shell_settings_are_seeded_with_defaults() {
        let (_dir, db) = db();
        for (key, value) in [
            (SETTING_UI_LOCALE, "system"),
            (SETTING_APP_CLOSE_BEHAVIOR, "tray"),
            (SETTING_APP_NOTIFY_ENABLED, "true"),
            (SETTING_APP_NOTIFY_SCRIPT, "true"),
            (SETTING_APP_NOTIFY_OCR, "true"),
            (SETTING_APP_NOTIFY_UPDATE, "true"),
            (SETTING_APP_HOTKEY_LAUNCHER, DEFAULT_APP_HOTKEY_LAUNCHER),
        ] {
            assert_eq!(
                SettingsService::get(&db, key).expect("get").as_deref(),
                Some(value),
                "{key}"
            );
        }
        // 自启不补默认：没写过就是没写过，由启动装配按是否安装版取
        assert_eq!(
            SettingsService::get_autostart(&db).expect("autostart"),
            None
        );
    }

    #[test]
    fn enum_and_flag_settings_reject_unknown_values() {
        let (_dir, db) = db();
        for (key, value) in [
            (SETTING_UI_LOCALE, "fr"),
            (SETTING_APP_CLOSE_BEHAVIOR, "exit"),
            (SETTING_APP_NOTIFY_SCRIPT, "yes"),
            (SETTING_APP_SHOW_WINDOW_NEXT_START, "1"),
        ] {
            assert_eq!(
                code_of(SettingsService::set(&db, key, value)),
                "validation_error",
                "{key}={value}"
            );
        }
        for (key, value) in [
            (SETTING_UI_LOCALE, "en"),
            (SETTING_UI_LOCALE, "zh-CN"),
            (SETTING_APP_CLOSE_BEHAVIOR, "quit"),
            (SETTING_APP_NOTIFY_OCR, "false"),
        ] {
            SettingsService::set(&db, key, value).expect("accepted");
        }
        // 自启要先写系统里的自启项，只能走 set_autostart
        assert_eq!(
            code_of(SettingsService::set(&db, SETTING_APP_AUTOSTART, "true")),
            "validation_error"
        );
    }

    #[test]
    fn launcher_hotkey_is_normalized_and_cannot_take_a_script_hotkey() {
        let (_dir, db) = db();
        SettingsService::set(&db, SETTING_APP_HOTKEY_LAUNCHER, " Ctrl+Alt+Space ").expect("set");
        assert_eq!(
            SettingsService::get(&db, SETTING_APP_HOTKEY_LAUNCHER)
                .expect("get")
                .as_deref(),
            Some("control+alt+Space")
        );
        // 空串 = 不绑定
        SettingsService::set(&db, SETTING_APP_HOTKEY_LAUNCHER, "").expect("unbind");
        assert_eq!(
            SettingsService::get(&db, SETTING_APP_HOTKEY_LAUNCHER)
                .expect("get")
                .as_deref(),
            Some("")
        );
        assert_eq!(
            code_of(SettingsService::set(
                &db,
                SETTING_APP_HOTKEY_LAUNCHER,
                "Nope+X"
            )),
            "app.hotkey_invalid"
        );

        let script = ScriptsService::create(
            &db,
            ScriptCreate {
                name: "bound".into(),
                description: String::new(),
                body: "print(1)".into(),
                language_id: "python".into(),
                params_schema: Vec::new(),
            },
        )
        .expect("script");
        let payload = ScriptUpdate {
            name: script.name.clone(),
            description: script.description.clone(),
            body: script.body.clone(),
            workspace_path: None,
            language_id: script.language_id.clone(),
            hotkey: Some("Ctrl+Alt+K".into()),
            timeout_ms: None,
            runtime_id: None,
            env: HashMap::new(),
            params_schema: Vec::new(),
        };
        ScriptsService::update(&db, script.id, payload).expect("bind script");
        assert_eq!(
            code_of(SettingsService::set(
                &db,
                SETTING_APP_HOTKEY_LAUNCHER,
                "Ctrl+Alt+K"
            )),
            "app.hotkey_taken"
        );
    }

    #[test]
    fn ocr_history_and_screenshot_settings_are_seeded_and_validated() {
        let (_dir, db) = db();
        for (key, value) in [
            (SETTING_OCR_HISTORY_ENABLED, "true"),
            (SETTING_OCR_HISTORY_LIMIT, "200"),
            (SETTING_OCR_HISTORY_DAYS, "30"),
            (SETTING_OCR_SCREENSHOT_COPY, "true"),
            (SETTING_APP_HOTKEY_SCREENSHOT, DEFAULT_APP_HOTKEY_SCREENSHOT),
        ] {
            assert_eq!(
                SettingsService::get(&db, key).expect("get").as_deref(),
                Some(value),
                "{key}"
            );
        }
        for (key, value) in [
            (SETTING_OCR_HISTORY_LIMIT, "10001"),
            (SETTING_OCR_HISTORY_DAYS, "x"),
            (SETTING_OCR_HISTORY_ENABLED, "on"),
            (SETTING_OCR_SCREENSHOT_COPY, "1"),
        ] {
            assert_eq!(
                code_of(SettingsService::set(&db, key, value)),
                "validation_error",
                "{key}={value}"
            );
        }
        // 0 = 不限
        SettingsService::set(&db, SETTING_OCR_HISTORY_LIMIT, "0").expect("unlimited");
        assert_eq!(SettingsService::ocr_history_limit(&db).expect("limit"), 0);
        assert_eq!(SettingsService::ocr_history_days(&db).expect("days"), 30);
    }

    #[test]
    fn app_hotkeys_cannot_take_each_other() {
        let (_dir, db) = db();
        assert_eq!(
            code_of(SettingsService::set(
                &db,
                SETTING_APP_HOTKEY_SCREENSHOT,
                "Ctrl+Alt+Space"
            )),
            "app.hotkey_reserved_launcher"
        );
        assert_eq!(
            code_of(SettingsService::set(
                &db,
                SETTING_APP_HOTKEY_LAUNCHER,
                "Ctrl+Alt+O"
            )),
            "app.hotkey_reserved_screenshot"
        );
        // 空串 = 不绑定，让出来的键可以给另一个
        SettingsService::set(&db, SETTING_APP_HOTKEY_SCREENSHOT, "").expect("unbind");
        SettingsService::set(&db, SETTING_APP_HOTKEY_LAUNCHER, "Ctrl+Alt+O").expect("take it");
        assert_eq!(
            SettingsService::get(&db, SETTING_APP_HOTKEY_LAUNCHER)
                .expect("get")
                .as_deref(),
            Some("control+alt+KeyO")
        );
    }
}
