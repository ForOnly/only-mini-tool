//! 脚本增删改查：名称、语言、运行时绑定、参数 schema、超时覆盖的校验在此，SQL 在 repository。

use crate::domain::{
    normalize_hotkey, ModuleKind, ScriptCreate, ScriptDto, ScriptParamDef, ScriptSummary,
    ScriptUpdate, SETTING_APP_HOTKEY_LAUNCHER, SETTING_APP_HOTKEY_SCREENSHOT,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::repository::script_runs::ScriptRunsRepo;
use crate::repository::scripts::ScriptsRepo;
use crate::services::languages::LanguageService;
use crate::services::runtimes::RuntimeService;
use crate::services::settings_service::SettingsService;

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
        let language = LanguageService::get(db, payload.language_id.trim())?;
        payload.language_id = language.id.clone();
        check_params_schema(
            &mut payload.params_schema,
            language.params_module == ModuleKind::Python,
        )?;
        db.with_conn(|conn| ScriptsRepo::create(conn, &payload))
    }

    pub fn update(
        db: &Database,
        id: i64,
        mut payload: ScriptUpdate,
    ) -> Result<ScriptDto, AppError> {
        Self::normalize_update(db, Some(id), &mut payload)?;
        db.with_conn(|conn| ScriptsRepo::update(conn, id, &payload))
    }

    /// 整体更新的归一化与校验；编辑页保存、导入脚本包走同一套。
    /// `script_id` 是被更新的脚本，查快捷键冲突时不算它自己。
    pub(super) fn normalize_update(
        db: &Database,
        script_id: Option<i64>,
        payload: &mut ScriptUpdate,
    ) -> Result<(), AppError> {
        payload.name = validate::validate_name(&payload.name)?;
        payload.description = payload.description.trim().to_string();
        let language = LanguageService::get(db, payload.language_id.trim())?;
        payload.language_id = language.id.clone();
        // Python 关键字只在参数模块是 Python dataclass 时才是非法字段名
        check_params_schema(
            &mut payload.params_schema,
            language.params_module == ModuleKind::Python,
        )?;
        let workspace =
            validate::validate_workspace(payload.workspace_path.as_deref().unwrap_or(""))?;
        payload.workspace_path = (!workspace.is_empty()).then_some(workspace);
        payload.timeout_ms = payload
            .timeout_ms
            .map(validate::validate_timeout_ms)
            .transpose()?;
        payload.hotkey =
            normalize_script_hotkey(db, script_id, payload.hotkey.as_deref().unwrap_or(""))?;
        // 绑定的运行时必须存在，且与脚本同语言
        if let Some(runtime_id) = payload.runtime_id {
            let runtime = RuntimeService::get(db, runtime_id)?;
            if runtime.language_id != language.id {
                return Err(AppError::coded(
                    "scripts.runtime_language_mismatch",
                    runtime.name,
                ));
            }
        }
        Ok(())
    }

    /// 固定或取消固定。不算一次修改，不改变最近活动的排序。
    pub fn set_pinned(db: &Database, id: i64, pinned: bool) -> Result<ScriptDto, AppError> {
        db.with_conn(|conn| ScriptsRepo::set_pinned(conn, id, pinned))
    }

    /// 复制副本：正文、语言、运行时、参数、环境变量、workspace 与超时一并复制；
    /// 固定状态、快捷键与运行历史不带（快捷键在应用里必须唯一）。
    pub fn duplicate(db: &Database, id: i64) -> Result<ScriptDto, AppError> {
        let source = Self::get(db, id)?;
        let name = unique_name(db, &source.name, 2)?;
        db.with_tx(|conn| {
            let update = ScriptUpdate {
                name: name.clone(),
                description: source.description,
                body: source.body,
                workspace_path: source.workspace_path,
                language_id: source.language_id,
                hotkey: None,
                timeout_ms: source.timeout_ms,
                runtime_id: source.runtime_id,
                env: source.env,
                params_schema: source.params_schema,
            };
            let created = ScriptsRepo::create(
                conn,
                &ScriptCreate {
                    name,
                    description: update.description.clone(),
                    body: update.body.clone(),
                    language_id: update.language_id.clone(),
                    params_schema: update.params_schema.clone(),
                },
            )?;
            ScriptsRepo::update(conn, created.id, &update)
        })
    }

    /// 删除脚本，连同它的运行历史（同一事务）；返回被删记录的运行 id，输出快照据此清理。
    pub fn delete(db: &Database, id: i64) -> Result<Vec<String>, AppError> {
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

/// key 去首尾空白后再校验：参数值按 key 取，带着空白前后端对不上
fn check_params_schema(schema: &mut [ScriptParamDef], python_module: bool) -> Result<(), AppError> {
    for def in schema.iter_mut() {
        def.key = def.key.trim().to_string();
    }
    validate::validate_params_schema(schema, python_module)
}

/// 脚本的全局快捷键：空串表示不绑。写法规范化后查冲突——应用自己的快捷键和别的脚本的都不能撞。
fn normalize_script_hotkey(
    db: &Database,
    script_id: Option<i64>,
    raw: &str,
) -> Result<Option<String>, AppError> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let canonical = normalize_hotkey(raw)?;
    // 应用自己的两个快捷键（启动器、截图识别）都不能撞
    for (key, code) in [
        (SETTING_APP_HOTKEY_LAUNCHER, "app.hotkey_reserved"),
        (
            SETTING_APP_HOTKEY_SCREENSHOT,
            "scripts.hotkey_reserved_screenshot",
        ),
    ] {
        if SettingsService::get(db, key)?.as_deref() == Some(canonical.as_str()) {
            return Err(AppError::coded(code, canonical));
        }
    }
    match db.with_conn(|conn| ScriptsRepo::hotkey_owner(conn, &canonical, script_id))? {
        Some(name) => Err(AppError::coded("scripts.hotkey_taken", name)),
        None => Ok(Some(canonical)),
    }
}

/// 给副本或导入的脚本起一个不重名的名字：`first` 为 1 时原名可用就用原名，
/// 否则依次试「原名 (n)」。名称唯一性区分大小写，与库里的约束一致。
pub(super) fn unique_name(db: &Database, base: &str, first: u32) -> Result<String, AppError> {
    for n in first..1000 {
        let candidate = if n == first && first == 1 {
            base.to_string()
        } else {
            format!("{base} ({n})")
        };
        if !db.with_conn(|conn| ScriptsRepo::name_exists(conn, &candidate))? {
            return Ok(candidate);
        }
    }
    Err(AppError::coded("scripts.name_exists", base))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ScriptParamPassAs;
    use crate::test_support::TempDir;

    fn db() -> (TempDir, Database) {
        let dir = TempDir::new("scripts-crud");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        (dir, db)
    }

    fn create(db: &Database, name: &str) -> ScriptDto {
        ScriptsService::create(
            db,
            ScriptCreate {
                name: name.into(),
                description: "d".into(),
                body: "print(1)".into(),
                language_id: "python".into(),
                params_schema: Vec::new(),
            },
        )
        .expect("create")
    }

    fn create_payload(name: &str) -> ScriptCreate {
        ScriptCreate {
            name: name.into(),
            description: "d".into(),
            body: "print(1)".into(),
            language_id: "python".into(),
            params_schema: vec![crate::domain::ScriptParamDef {
                key: "limit".into(),
                label: "Limit".into(),
                param_type: crate::domain::ScriptParamType::Number,
                required: false,
                default_value: None,
                options: Vec::new(),
                path_mode: None,
                pass_as: ScriptParamPassAs::Arg,
                description: None,
                min: None,
                max: None,
                step: None,
            }],
        }
    }

    fn update_of(script: &ScriptDto) -> ScriptUpdate {
        ScriptUpdate {
            name: script.name.clone(),
            description: script.description.clone(),
            body: script.body.clone(),
            workspace_path: script.workspace_path.clone(),
            language_id: script.language_id.clone(),
            hotkey: script.hotkey.clone(),
            timeout_ms: script.timeout_ms,
            runtime_id: script.runtime_id,
            env: script.env.clone(),
            params_schema: script.params_schema.clone(),
        }
    }

    fn code_of<T: std::fmt::Debug>(result: Result<T, AppError>) -> &'static str {
        match result.expect_err("must be rejected") {
            AppError::Coded { code, .. } => code,
            other => panic!("expected coded error, got {other:?}"),
        }
    }

    #[test]
    fn update_accepts_timeout_in_range_and_rejects_out_of_range() {
        let (_dir, db) = db();
        let script = create(&db, "t");

        let mut payload = update_of(&script);
        payload.timeout_ms = Some(1_000);
        let updated = ScriptsService::update(&db, script.id, payload).expect("lower bound");
        assert_eq!(updated.timeout_ms, Some(1_000));

        let mut payload = update_of(&script);
        payload.timeout_ms = Some(999);
        assert_eq!(
            code_of(ScriptsService::update(&db, script.id, payload)),
            "scripts.timeout_invalid"
        );

        let mut payload = update_of(&script);
        payload.timeout_ms = Some(24 * 60 * 60 * 1000 + 1);
        assert_eq!(
            code_of(ScriptsService::update(&db, script.id, payload)),
            "scripts.timeout_invalid"
        );
    }

    #[test]
    fn script_hotkey_is_normalized_and_must_be_unique() {
        let (_dir, db) = db();
        SettingsService::set_raw(&db, SETTING_APP_HOTKEY_LAUNCHER, "control+alt+Space")
            .expect("app hotkey");
        SettingsService::set_raw(&db, SETTING_APP_HOTKEY_SCREENSHOT, "control+alt+KeyO")
            .expect("screenshot hotkey");
        let script = create(&db, "hot");
        let other = create(&db, "other");

        let mut payload = update_of(&script);
        payload.hotkey = Some(" Ctrl+Alt+K ".into());
        let updated = ScriptsService::update(&db, script.id, payload).expect("bind");
        assert_eq!(updated.hotkey.as_deref(), Some("control+alt+KeyK"));

        // 与应用自己的、别的脚本的重复，或不带修饰键，都拒绝
        let mut payload = update_of(&other);
        payload.hotkey = Some("Ctrl+Alt+Space".into());
        assert_eq!(
            code_of(ScriptsService::update(&db, other.id, payload)),
            "app.hotkey_reserved"
        );
        // 截图识别的默认快捷键同样留给应用
        let mut payload = update_of(&other);
        payload.hotkey = Some("Ctrl+Alt+O".into());
        assert_eq!(
            code_of(ScriptsService::update(&db, other.id, payload)),
            "scripts.hotkey_reserved_screenshot"
        );
        let mut payload = update_of(&other);
        payload.hotkey = Some("Ctrl+Alt+K".into());
        assert_eq!(
            code_of(ScriptsService::update(&db, other.id, payload)),
            "scripts.hotkey_taken"
        );
        let mut payload = update_of(&other);
        payload.hotkey = Some("K".into());
        assert_eq!(
            code_of(ScriptsService::update(&db, other.id, payload)),
            "app.hotkey_needs_modifier"
        );

        // 原样保存自己不算冲突；清空即解绑
        let payload = update_of(&updated);
        assert!(ScriptsService::update(&db, script.id, payload)
            .expect("keep")
            .hotkey
            .is_some());
        let mut payload = update_of(&updated);
        payload.hotkey = Some(String::new());
        assert_eq!(
            ScriptsService::update(&db, script.id, payload)
                .expect("unbind")
                .hotkey,
            None
        );

        // 副本不带走快捷键
        let mut payload = update_of(&updated);
        payload.hotkey = Some("Ctrl+Alt+K".into());
        ScriptsService::update(&db, script.id, payload).expect("bind again");
        let copy = ScriptsService::duplicate(&db, script.id).expect("duplicate");
        assert_eq!(copy.hotkey, None);
    }

    #[test]
    fn pin_does_not_touch_updated_at_or_count_as_activity() {
        let (_dir, db) = db();
        let script = create(&db, "p");
        let pinned = ScriptsService::set_pinned(&db, script.id, true).expect("pin");
        assert!(pinned.pinned);
        assert_eq!(pinned.updated_at, script.updated_at);
        assert!(ScriptsService::list(&db).expect("list")[0].pinned);

        let err = ScriptsService::set_pinned(&db, script.id + 100, true).expect_err("missing");
        assert!(matches!(err, AppError::NotFound { .. }));
    }

    #[test]
    fn duplicate_copies_content_but_not_pin_and_takes_a_free_name() {
        let (_dir, db) = db();
        let source = create(&db, "demo");
        let mut payload = update_of(&source);
        payload.env.insert("TOKEN".into(), "x".into());
        payload.timeout_ms = Some(2_000);
        payload.params_schema.push(crate::domain::ScriptParamDef {
            key: "limit".into(),
            label: "Limit".into(),
            param_type: crate::domain::ScriptParamType::Number,
            required: false,
            default_value: None,
            options: Vec::new(),
            path_mode: None,
            pass_as: ScriptParamPassAs::Arg,
            description: None,
            min: None,
            max: None,
            step: None,
        });
        let source = ScriptsService::update(&db, source.id, payload).expect("update");
        ScriptsService::set_pinned(&db, source.id, true).expect("pin");

        let copy = ScriptsService::duplicate(&db, source.id).expect("duplicate");
        assert_eq!(copy.name, "demo (2)");
        assert_eq!(copy.body, source.body);
        assert_eq!(copy.timeout_ms, Some(2_000));
        assert_eq!(copy.env["TOKEN"], "x");
        assert_eq!(copy.params_schema.len(), 1);
        assert!(!copy.pinned, "pin is per script, not copied");

        let third = ScriptsService::duplicate(&db, source.id).expect("duplicate again");
        assert_eq!(third.name, "demo (3)");

        let err = ScriptsService::duplicate(&db, source.id + 100).expect_err("missing");
        assert!(matches!(err, AppError::NotFound { .. }));
    }

    #[test]
    fn delete_reports_run_ids_of_the_removed_history() {
        let (_dir, db) = db();
        let script = create(&db, "gone");
        let run_id = uuid::Uuid::new_v4().to_string();
        db.with_conn(|conn| {
            ScriptRunsRepo::insert(
                conn,
                script.id,
                &crate::repository::script_runs::NewScriptRun {
                    run_id: Some(run_id.clone()),
                    duration_ms: 1,
                    status: crate::domain::ScriptRunStatus::Completed,
                    exit_code: Some(0),
                    runtime_ref: None,
                    command: "x".into(),
                    params: std::collections::HashMap::new(),
                },
            )
        })
        .expect("insert run");

        let removed = ScriptsService::delete(&db, script.id).expect("delete");
        assert_eq!(removed, vec![run_id]);
        let err = ScriptsService::duplicate(&db, script.id).expect_err("gone");
        assert!(matches!(err, AppError::NotFound { .. }));
    }

    #[test]
    fn create_takes_a_params_schema_and_validates_it_like_update() {
        let (_dir, db) = db();
        let mut payload = create_payload("demo");
        payload.params_schema[0].key = " limit ".into();
        let created = ScriptsService::create(&db, payload).expect("create with schema");
        assert_eq!(created.params_schema.len(), 1);
        assert_eq!(created.params_schema[0].key, "limit");

        payload = create_payload("bad");
        payload.params_schema[0].key = "class".into();
        assert_eq!(
            code_of(ScriptsService::create(&db, payload)),
            "scripts.param_key_python_keyword"
        );
    }
}
