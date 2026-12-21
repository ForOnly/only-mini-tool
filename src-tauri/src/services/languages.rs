//! 语言定义：校验、增删改、恢复内置、定义文件的导入导出。运行路径只读库里的定义；
//! 落文件与拼命令在 `launch`，参数模块生成器在 `params`。

pub mod launch;
pub mod params;

use std::path::Path;

use crate::domain::{built_in_languages, split_args, LanguageDef, LanguagePackage};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::repository::languages::LanguagesRepo;
use crate::repository::runtimes::RuntimesRepo;
use crate::repository::scripts::ScriptsRepo;

pub struct LanguageService;

/// 字段上限：够放一段前置行或一个探测脚本，又不至于把整份文件误贴进来。
const MAX_PRELUDE_BYTES: usize = 4 * 1024;
const MAX_PROBE_BYTES: usize = 16 * 1024;
const MAX_LIST_ITEMS: usize = 32;

const PACKAGE_FORMAT: &str = "only-mini-tool/language";
const PACKAGE_VERSION: u32 = 1;
/// 导入文件的大小上限，与脚本包相同。
const MAX_IMPORT_BYTES: usize = 4 * 1024 * 1024;

impl LanguageService {
    pub fn list(db: &Database) -> Result<Vec<LanguageDef>, AppError> {
        db.with_conn(LanguagesRepo::list)
    }

    pub fn get(db: &Database, id: &str) -> Result<LanguageDef, AppError> {
        db.with_conn(|conn| LanguagesRepo::get(conn, id))?
            .ok_or_else(|| AppError::coded("scripts.language_not_found", id))
    }

    /// 新增：标识已存在报错（不当作修改）。
    pub fn create(db: &Database, payload: LanguageDef) -> Result<LanguageDef, AppError> {
        let mut def = validate(payload)?;
        def.built_in = false;
        db.with_conn(|conn| {
            if LanguagesRepo::get(conn, &def.id)?.is_some() {
                return Err(AppError::coded(
                    "scripts.language_id_exists",
                    def.id.clone(),
                ));
            }
            LanguagesRepo::insert(conn, &def)?;
            LanguagesRepo::get(conn, &def.id)?.ok_or_else(|| AppError::InternalError {
                message: "language vanished right after insert".into(),
            })
        })
    }

    /// 标识不可改：载荷里的 id 必须就是路径上的那个；`builtIn` 保持库里原值。
    pub fn update(db: &Database, id: &str, payload: LanguageDef) -> Result<LanguageDef, AppError> {
        if payload.id.trim() != id {
            return Err(AppError::coded("scripts.language_id_invalid", id));
        }
        let mut def = validate(payload)?;
        db.with_conn(|conn| {
            let existing = LanguagesRepo::get(conn, id)?
                .ok_or_else(|| AppError::coded("scripts.language_not_found", id))?;
            def.built_in = existing.built_in;
            LanguagesRepo::update(conn, &def)?;
            LanguagesRepo::get(conn, id)?.ok_or_else(|| AppError::InternalError {
                message: "language vanished right after update".into(),
            })
        })
    }

    /// 删除：有脚本或运行时在用就拒绝，并列出它们的名字。
    pub fn delete(db: &Database, id: &str) -> Result<(), AppError> {
        db.with_conn(|conn| {
            if LanguagesRepo::get(conn, id)?.is_none() {
                return Err(AppError::coded("scripts.language_not_found", id));
            }
            let mut used = ScriptsRepo::names_by_language(conn, id)?;
            used.extend(RuntimesRepo::names_by_language(conn, id)?);
            if !used.is_empty() {
                return Err(AppError::coded("scripts.language_in_use", used.join(", ")));
            }
            LanguagesRepo::delete(conn, id)
        })
    }

    /// 恢复内置定义；自定义语言没有可恢复的版本。
    pub fn reset(db: &Database, id: &str) -> Result<LanguageDef, AppError> {
        let mut built_in = built_in_languages()
            .into_iter()
            .find(|def| def.id == id)
            .ok_or_else(|| AppError::coded("scripts.language_not_builtin", id))?;
        db.with_conn(|conn| {
            let existing = LanguagesRepo::get(conn, id)?
                .ok_or_else(|| AppError::coded("scripts.language_not_found", id))?;
            if !existing.built_in {
                return Err(AppError::coded("scripts.language_not_builtin", id));
            }
            built_in.built_in = true;
            LanguagesRepo::update(conn, &built_in)?;
            LanguagesRepo::get(conn, id)?.ok_or_else(|| AppError::InternalError {
                message: "language vanished right after reset".into(),
            })
        })
    }

    /// 导出成语言定义文件（JSON）。
    pub fn export_file(db: &Database, id: &str, path: &Path) -> Result<(), AppError> {
        let definition = exportable_language(&Self::get(db, id)?);
        let package = LanguagePackage {
            format: PACKAGE_FORMAT.to_string(),
            version: PACKAGE_VERSION,
            definition,
        };
        let json = serde_json::to_string_pretty(&package).map_err(|e| AppError::InternalError {
            message: format!("serialize language package: {e}"),
        })?;
        std::fs::write(path, json).map_err(|e| {
            AppError::coded("scripts.export_failed", format!("{}: {e}", path.display()))
        })
    }

    /// 从语言定义文件导入。标识已存在时默认拒绝（`overwrite` 才覆盖）——覆盖会冲掉这台机器上
    /// 改过的定义；内置语言被覆盖后仍是内置，可以用「恢复内置」退回来。
    pub fn import_file(
        db: &Database,
        path: &Path,
        overwrite: bool,
    ) -> Result<LanguageDef, AppError> {
        let bytes = std::fs::read(path).map_err(|e| {
            AppError::coded(
                "scripts.import_unreadable",
                format!("{}: {e}", path.display()),
            )
        })?;
        if bytes.len() > MAX_IMPORT_BYTES {
            return Err(AppError::coded(
                "scripts.import_too_large",
                bytes.len().to_string(),
            ));
        }
        let package: LanguagePackage = serde_json::from_slice(&bytes)
            .map_err(|e| AppError::coded("scripts.language_import_invalid", e.to_string()))?;
        if package.format != PACKAGE_FORMAT {
            return Err(AppError::coded(
                "scripts.language_import_invalid",
                &package.format,
            ));
        }
        if package.version != PACKAGE_VERSION {
            return Err(AppError::coded(
                "scripts.language_import_invalid",
                format!("version {}", package.version),
            ));
        }
        let id = package.definition.id.trim().to_string();
        let exists = db
            .with_conn(|conn| LanguagesRepo::get(conn, &id))?
            .is_some();
        match (exists, overwrite) {
            (false, _) => Self::create(db, package.definition),
            (true, false) => Err(AppError::coded("scripts.language_id_exists", &id)),
            (true, true) => Self::update(db, &id, package.definition),
        }
    }
}

/// 文件里的语言定义不带本机的绝对路径：默认程序若写的是绝对路径，导入方按自己的情况再配。
pub fn exportable_language(def: &LanguageDef) -> LanguageDef {
    let mut export = def.clone();
    if Path::new(&export.default_program).is_absolute() {
        export.default_program.clear();
    }
    export
}

/// 校验并归一化：首尾空白去掉，格式不合法的带码报错。
fn validate(def: LanguageDef) -> Result<LanguageDef, AppError> {
    let id = def.id.trim().to_string();
    let id_ok = id.len() <= 32
        && id.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if !id_ok {
        return Err(AppError::coded(
            "scripts.language_id_invalid",
            def.id.trim(),
        ));
    }

    let label = def.label.trim();
    if label.is_empty() || label.chars().count() > 64 {
        return Err(AppError::coded("scripts.language_label_required", ""));
    }

    let extension = def.extension.trim().to_string();
    if extension.is_empty()
        || extension.len() > 16
        || !extension.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return Err(AppError::coded(
            "scripts.language_extension_invalid",
            def.extension.trim(),
        ));
    }

    if def.prelude.len() > MAX_PRELUDE_BYTES {
        return Err(AppError::coded("scripts.language_too_large", "prelude"));
    }
    if def.probe.len() > MAX_PROBE_BYTES {
        return Err(AppError::coded("scripts.language_too_large", "probe"));
    }
    if def.env.len() > MAX_LIST_ITEMS {
        return Err(AppError::coded("scripts.language_too_large", "env"));
    }
    if split_args(&def.default_args)?.len() > MAX_LIST_ITEMS {
        return Err(AppError::coded("scripts.language_too_large", "defaultArgs"));
    }
    for (key, value) in &def.env {
        if key.trim().is_empty() || key.contains('=') || key.contains('\0') || value.contains('\0')
        {
            return Err(AppError::coded("scripts.language_env_invalid", key));
        }
    }

    let editor_language = def.editor_language.trim().to_string();
    let editor_ok = editor_language.is_empty()
        || (editor_language.len() <= 32
            && editor_language
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && editor_language
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '+' || c == '-'));
    if !editor_ok {
        return Err(AppError::coded(
            "scripts.language_editor_language_invalid",
            &editor_language,
        ));
    }

    Ok(LanguageDef {
        id,
        label: label.to_string(),
        extension,
        prelude: def.prelude.trim_end().to_string(),
        default_program: def.default_program.trim().to_string(),
        default_args: def.default_args.trim().to_string(),
        editor_language,
        ..def
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{FormatterKind, LaunchStyle, LineEndings, ModuleKind};
    use crate::repository::runtimes::RuntimesRepo;
    use crate::test_support::TempDir;

    fn def(id: &str) -> LanguageDef {
        LanguageDef {
            id: id.into(),
            label: "Demo".into(),
            built_in: false,
            extension: "demo".into(),
            line_endings: LineEndings::Lf,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "demo".into(),
            default_args: String::new(),
            env: std::collections::BTreeMap::new(),
            params_module: ModuleKind::None,
            formatter: FormatterKind::None,
            probe: "print(1)".into(),
            editor_language: String::new(),
        }
    }

    fn db(dir: &std::path::Path) -> Database {
        Database::in_memory(dir).expect("in-memory db")
    }

    /// 校验错误必须带码，返回该码
    fn code_of<T: std::fmt::Debug>(result: Result<T, AppError>) -> &'static str {
        match result.expect_err("must be rejected") {
            AppError::Coded { code, .. } => code,
            other => panic!("expected coded error, got {other:?}"),
        }
    }

    #[test]
    fn create_normalizes_and_rejects_bad_fields() {
        let dir = TempDir::new("lang-service");
        let db = db(dir.path());
        let mut payload = def("my-lang");
        payload.label = "  My Lang  ".into();
        payload.extension = " ml ".into();
        payload.editor_language = " xml ".into();
        payload.prelude = "-- hi\n\n".into();
        let created = LanguageService::create(&db, payload).expect("create");
        assert_eq!(created.label, "My Lang");
        assert_eq!(created.extension, "ml");
        assert_eq!(created.editor_language, "xml");
        assert_eq!(created.prelude, "-- hi");
        assert!(!created.built_in);

        let mut bad = def("My-Lang");
        assert_eq!(
            code_of(LanguageService::create(&db, bad.clone())),
            "scripts.language_id_invalid"
        );
        bad.id = "a.b".into();
        assert_eq!(
            code_of(LanguageService::create(&db, bad.clone())),
            "scripts.language_id_invalid"
        );
        bad.id = "ok".into();
        bad.label = "  ".into();
        assert_eq!(
            code_of(LanguageService::create(&db, bad.clone())),
            "scripts.language_label_required"
        );
        bad.label = "ok".into();
        bad.extension = "c++".into();
        assert_eq!(
            code_of(LanguageService::create(&db, bad.clone())),
            "scripts.language_extension_invalid"
        );
        bad.extension = "cpp".into();
        bad.editor_language = "C Sharp".into();
        assert_eq!(
            code_of(LanguageService::create(&db, bad.clone())),
            "scripts.language_editor_language_invalid"
        );
        bad.editor_language = "csharp".into();
        bad.env.insert("A=B".into(), "1".into());
        assert_eq!(
            code_of(LanguageService::create(&db, bad.clone())),
            "scripts.language_env_invalid"
        );
        bad.env.clear();
        bad.probe = "x".repeat(16 * 1024 + 1);
        assert_eq!(
            code_of(LanguageService::create(&db, bad)),
            "scripts.language_too_large"
        );
    }

    #[test]
    fn id_is_immutable_and_duplicates_are_rejected() {
        let dir = TempDir::new("lang-service");
        let db = db(dir.path());
        assert_eq!(
            code_of(LanguageService::create(&db, def("python"))),
            "scripts.language_id_exists"
        );
        assert_eq!(
            code_of(LanguageService::update(&db, "python", def("other"))),
            "scripts.language_id_invalid"
        );
        assert_eq!(
            code_of(LanguageService::update(&db, "nope", def("nope"))),
            "scripts.language_not_found"
        );
        assert_eq!(
            code_of(LanguageService::reset(&db, "nope")),
            "scripts.language_not_builtin"
        );
    }

    #[test]
    fn update_keeps_built_in_flag_and_reset_restores_definition() {
        let dir = TempDir::new("lang-service");
        let db = db(dir.path());
        let mut edited = LanguageService::get(&db, "batch").expect("built-in");
        edited.extension = "bat".into();
        edited.bom = true;
        let saved = LanguageService::update(&db, "batch", edited).expect("update");
        assert_eq!(saved.extension, "bat");
        assert!(saved.built_in && saved.bom);

        let restored = LanguageService::reset(&db, "batch").expect("reset");
        assert_eq!(restored.extension, "cmd");
        assert!(!restored.bom);
        assert!(restored.built_in);

        let custom = LanguageService::create(&db, def("mine")).expect("create");
        assert_eq!(
            code_of(LanguageService::reset(&db, &custom.id)),
            "scripts.language_not_builtin"
        );
    }

    #[test]
    fn delete_refuses_while_scripts_or_runtimes_use_the_language() {
        use crate::domain::ScriptCreate;

        let dir = TempDir::new("lang-service");
        let db = db(dir.path());
        LanguageService::create(&db, def("elixir")).expect("create");
        LanguageService::delete(&db, "elixir").expect("unused language can be deleted");
        assert_eq!(
            code_of(LanguageService::get(&db, "elixir")),
            "scripts.language_not_found"
        );

        LanguageService::create(&db, def("crystal")).expect("create");
        db.with_conn(|conn| {
            ScriptsRepo::create(
                conn,
                &ScriptCreate {
                    name: "crawl".into(),
                    description: String::new(),
                    body: String::new(),
                    language_id: "crystal".into(),
                    params_schema: Vec::new(),
                },
            )?;
            RuntimesRepo::insert(conn, "Crystal 3", "crystal", "crystal", &[])?;
            Ok(())
        })
        .expect("seed users");
        let err = LanguageService::delete(&db, "crystal").expect_err("in use");
        assert!(
            matches!(&err, AppError::Coded { code: "scripts.language_in_use", message } if message == "crawl, Crystal 3"),
            "got: {err:?}"
        );

        // 用它的脚本和运行时都清掉之后才能删
        db.with_conn(|conn| {
            conn.execute("DELETE FROM scripts", [])
                .expect("clear scripts");
            conn.execute("DELETE FROM runtimes WHERE language_id = 'crystal'", [])
                .expect("clear runtimes");
            Ok(())
        })
        .expect("clear users");
        LanguageService::delete(&db, "crystal").expect("no longer used");
    }

    #[test]
    fn language_file_roundtrip_and_overwrite_needs_consent() {
        let dir = TempDir::new("lang-file");
        let source = db(dir.path());
        let absolute = if cfg!(windows) {
            "C:\\tools\\mine\\mine.exe"
        } else {
            "/usr/bin/mine"
        };
        let mut mine = def("mine");
        mine.default_program = absolute.into();
        LanguageService::create(&source, mine).expect("create");

        let file = dir.path().join("mine.json");
        LanguageService::export_file(&source, "mine", &file).expect("export");

        // 换一台「机器」：按文件里的定义建出来，本机的绝对路径不带过去
        let other = db(TempDir::new("lang-file-other").path());
        let imported = LanguageService::import_file(&other, &file, false).expect("import");
        assert_eq!(imported.id, "mine");
        assert!(!imported.built_in);
        assert!(imported.default_program.is_empty());

        // 已存在的标识默认不覆盖；点了覆盖才换
        let mut edited = def("mine");
        edited.label = "Mine v2".into();
        LanguageService::update(&other, "mine", edited).expect("edit");
        assert_eq!(
            code_of(LanguageService::import_file(&other, &file, false)),
            "scripts.language_id_exists"
        );
        let restored = LanguageService::import_file(&other, &file, true).expect("overwrite");
        assert_eq!(restored.label, "Demo");
        assert!(!restored.built_in);

        // 覆盖内置语言：仍是内置，之后可以「恢复内置」
        let python_file = dir.path().join("python.json");
        LanguageService::export_file(&source, "python", &python_file).expect("export python");
        let covered = LanguageService::import_file(&other, &python_file, true).expect("overwrite");
        assert!(covered.built_in);
        assert_eq!(
            code_of(LanguageService::import_file(&other, &python_file, false)),
            "scripts.language_id_exists"
        );

        // 不是语言定义文件、坏了的 JSON、读不了的路径
        let script_file = dir.path().join("script.json");
        std::fs::write(&script_file, r#"{"format":"only-mini-tool/script"}"#).expect("write");
        assert_eq!(
            code_of(LanguageService::import_file(&other, &script_file, false)),
            "scripts.language_import_invalid"
        );
        let broken = dir.path().join("broken.json");
        std::fs::write(&broken, "{not json").expect("write");
        assert_eq!(
            code_of(LanguageService::import_file(&other, &broken, false)),
            "scripts.language_import_invalid"
        );
        assert_eq!(
            code_of(LanguageService::import_file(
                &other,
                &dir.path().join("missing.json"),
                false
            )),
            "scripts.import_unreadable"
        );
    }
}
