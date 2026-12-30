//! 脚本导入导出：脚本包（JSON）与单个代码文件。
//! 包里只带脚本自身与它用的语言定义；运行时路径和 workspace 是本机的东西，不带——
//! 导入后跟随语言默认运行时与全局默认 workspace。

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use crate::domain::{PackageLanguage, ScriptCreate, ScriptDto, ScriptPackage, ScriptUpdate};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::repository::scripts::ScriptsRepo;
use crate::services::languages::{exportable_language, LanguageService};

use super::crud::unique_name;
use super::{validate, ScriptsService};

const PACKAGE_FORMAT: &str = "only-mini-tool/script";
const PACKAGE_VERSION: u32 = 1;
/// 导入文件的大小上限：脚本是给人读的小文件，超出多半是选错了文件。
const MAX_IMPORT_BYTES: usize = 4 * 1024 * 1024;

impl ScriptsService {
    /// 导出为脚本包。`include_env` 为 false 时不带环境变量——里面可能有密钥，由用户决定。
    pub fn export_package(
        db: &Database,
        script_id: i64,
        path: &Path,
        include_env: bool,
    ) -> Result<(), AppError> {
        let script = Self::get(db, script_id)?;
        let language = LanguageService::get(db, &script.language_id)?;
        let package = ScriptPackage {
            format: PACKAGE_FORMAT.to_string(),
            version: PACKAGE_VERSION,
            name: script.name,
            description: script.description,
            language: PackageLanguage {
                id: language.id.clone(),
                // 内置语言每台机器上都有，不用带定义
                definition: (!language.built_in).then(|| exportable_language(&language)),
            },
            timeout_ms: script.timeout_ms,
            params_schema: script.params_schema,
            env: if include_env {
                script.env
            } else {
                HashMap::new()
            },
            body: script.body,
        };
        let json = serde_json::to_string_pretty(&package).map_err(|e| AppError::InternalError {
            message: format!("serialize script package: {e}"),
        })?;
        std::fs::write(path, json).map_err(|e| {
            AppError::coded("scripts.export_failed", format!("{}: {e}", path.display()))
        })
    }

    /// 从文件导入：`.json` 当脚本包，其余当作单个代码文件——按扩展名认语言，
    /// `language_id` 传了就以它为准（扩展名认不出来时由用户指定）。
    pub fn import_file(
        db: &Database,
        path: &Path,
        language_id: Option<&str>,
    ) -> Result<ScriptDto, AppError> {
        let unreadable = |e: std::io::Error| {
            AppError::coded(
                "scripts.import_unreadable",
                format!("{}: {e}", path.display()),
            )
        };
        // 先看大小再限长读：命令在主线程同步跑，把一个大文件整读完才拒绝会一直卡着界面
        let size = std::fs::metadata(path).map_err(unreadable)?.len();
        if size > MAX_IMPORT_BYTES as u64 {
            return Err(AppError::coded(
                "scripts.import_too_large",
                size.to_string(),
            ));
        }
        let file = std::fs::File::open(path).map_err(unreadable)?;
        let mut bytes = Vec::new();
        // 判完大小文件还可能变大：多限一个字节，读超了同样算太大
        file.take(MAX_IMPORT_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(unreadable)?;
        if bytes.len() > MAX_IMPORT_BYTES {
            return Err(AppError::coded(
                "scripts.import_too_large",
                bytes.len().to_string(),
            ));
        }
        let text = match String::from_utf8(bytes) {
            Ok(text) => text,
            // 旧脚本常是 GBK：按 GB18030 解，与脚本输出的解码同一个规则
            Err(err) => encoding_rs::GB18030.decode(err.as_bytes()).0.into_owned(),
        };
        // Windows 编辑器常给 UTF-8 文件加 BOM；正文里不留它，落临时文件时由语言定义决定
        let text = text.trim_start_matches('\u{feff}').to_string();
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            Self::import_package(db, &text)
        } else {
            Self::import_code(db, path, text, language_id)
        }
    }

    /// 粘贴导入：正文就是脚本包 JSON，与 `.json` 文件走同一条校验与落库路径。
    /// 大小上限与文件导入一致——命令在主线程同步跑。
    pub fn import_text(db: &Database, text: &str) -> Result<ScriptDto, AppError> {
        if text.len() > MAX_IMPORT_BYTES {
            return Err(AppError::coded(
                "scripts.import_too_large",
                text.len().to_string(),
            ));
        }
        Self::import_package(db, text.trim_start_matches('\u{feff}'))
    }

    fn import_package(db: &Database, text: &str) -> Result<ScriptDto, AppError> {
        let package: ScriptPackage = serde_json::from_str(text)
            .map_err(|e| AppError::coded("scripts.import_invalid", e.to_string()))?;
        if package.format != PACKAGE_FORMAT {
            return Err(AppError::coded("scripts.import_invalid", package.format));
        }
        if package.version != PACKAGE_VERSION {
            return Err(AppError::coded(
                "scripts.import_unsupported_version",
                package.version.to_string(),
            ));
        }
        let language = match LanguageService::get(db, package.language.id.trim()) {
            Ok(existing) => existing,
            // 这台机器上没有这种语言：按包里的定义建一个；包里没带定义就只能报找不到
            Err(AppError::Coded {
                code: "scripts.language_not_found",
                ..
            }) => match package.language.definition {
                Some(definition) => LanguageService::create(db, definition)?,
                None => {
                    return Err(AppError::coded(
                        "scripts.language_not_found",
                        package.language.id,
                    ));
                }
            },
            Err(other) => return Err(other),
        };
        let name = unique_name(db, &validate::validate_name(&package.name)?, 1)?;
        let mut update = ScriptUpdate {
            name,
            description: package.description,
            body: package.body,
            // workspace 是本机的路径，包里不带：落到全局默认 workspace
            workspace_path: None,
            language_id: language.id,
            // 快捷键是本机的绑定，包里不带
            hotkey: None,
            timeout_ms: package.timeout_ms,
            // 运行时同理：跟随语言的默认运行时
            runtime_id: None,
            env: package.env,
            params_schema: package.params_schema,
        };
        Self::normalize_update(db, None, &mut update)?;
        db.with_tx(|conn| {
            let created = ScriptsRepo::create(
                conn,
                &ScriptCreate {
                    name: update.name.clone(),
                    description: update.description.clone(),
                    body: update.body.clone(),
                    language_id: update.language_id.clone(),
                    params_schema: update.params_schema.clone(),
                },
            )?;
            ScriptsRepo::update(conn, created.id, &update)
        })
    }

    fn import_code(
        db: &Database,
        path: &Path,
        body: String,
        language_id: Option<&str>,
    ) -> Result<ScriptDto, AppError> {
        let language = match language_id {
            Some(id) => LanguageService::get(db, id.trim())?,
            None => {
                let extension = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(str::to_ascii_lowercase)
                    .filter(|ext| !ext.is_empty())
                    .ok_or_else(|| {
                        AppError::coded(
                            "scripts.import_language_unsupported",
                            path.display().to_string(),
                        )
                    })?;
                LanguageService::list(db)?
                    .into_iter()
                    .find(|def| def.extension.eq_ignore_ascii_case(&extension))
                    .ok_or_else(|| {
                        AppError::coded("scripts.import_language_unsupported", extension)
                    })?
            }
        };
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        Self::create(
            db,
            ScriptCreate {
                name: validate::validate_name(name)?,
                description: String::new(),
                body,
                language_id: language.id,
                params_schema: Vec::new(),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        LanguageDef, ModuleKind, ScriptParamDef, ScriptParamPassAs, ScriptParamType,
    };
    use crate::test_support::TempDir;

    fn test_db() -> (TempDir, Database) {
        let dir = TempDir::new("scripts-transfer");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        (dir, db)
    }

    fn create(db: &Database, name: &str, language_id: &str) -> ScriptDto {
        ScriptsService::create(
            db,
            ScriptCreate {
                name: name.into(),
                description: "desc".into(),
                body: "print('hi')".into(),
                language_id: language_id.into(),
                params_schema: Vec::new(),
            },
        )
        .expect("create")
    }

    fn code_of<T: std::fmt::Debug>(result: Result<T, AppError>) -> &'static str {
        match result.expect_err("must be rejected") {
            AppError::Coded { code, .. } => code,
            other => panic!("expected coded error, got {other:?}"),
        }
    }

    #[test]
    fn package_roundtrip_restores_script_but_not_machine_specific_paths() {
        let (dir, db) = test_db();
        let mut script = create(&db, "demo", "python");
        script = ScriptsService::update(
            &db,
            script.id,
            ScriptUpdate {
                name: "demo".into(),
                description: "desc".into(),
                body: "print('hi')".into(),
                workspace_path: Some(dir.path().to_string_lossy().into_owned()),
                language_id: "python".into(),
                hotkey: None,
                timeout_ms: Some(2_000),
                runtime_id: None,
                env: HashMap::from([("TOKEN".to_string(), "secret".to_string())]),
                params_schema: vec![ScriptParamDef {
                    key: "limit".into(),
                    label: "Limit".into(),
                    param_type: ScriptParamType::Number,
                    required: false,
                    default_value: Some("10".into()),
                    options: Vec::new(),
                    path_mode: None,
                    pass_as: ScriptParamPassAs::Arg,
                    description: None,
                    min: None,
                    max: None,
                    step: None,
                }],
            },
        )
        .expect("update");

        let full = dir.path().join("full.json");
        ScriptsService::export_package(&db, script.id, &full, true).expect("export full");
        let imported = ScriptsService::import_file(&db, &full, None).expect("import");
        // 重名时自动改名；workspace 是本机的路径，不进包；超时覆盖跟着脚本走
        assert_eq!(imported.name, "demo (2)");
        assert_eq!(imported.body, "print('hi')");
        assert_eq!(imported.params_schema.len(), 1);
        assert_eq!(
            imported.params_schema[0].default_value.as_deref(),
            Some("10")
        );
        assert_eq!(imported.env["TOKEN"], "secret");
        assert_eq!(imported.workspace_path, None);
        assert_eq!(imported.timeout_ms, Some(2_000));

        let bare = dir.path().join("bare.json");
        ScriptsService::export_package(&db, script.id, &bare, false).expect("export bare");
        let bare = ScriptsService::import_file(&db, &bare, None).expect("import bare");
        assert!(bare.env.is_empty(), "env is left out unless asked for");
    }

    #[test]
    fn custom_language_travels_with_the_package_without_absolute_program() {
        let (dir, db) = test_db();
        let language = LanguageService::create(
            &db,
            LanguageDef {
                default_program: if cfg!(windows) {
                    "C:\\tools\\ruby\\ruby.exe"
                } else {
                    "/usr/bin/ruby"
                }
                .into(),
                ..crate::domain::built_in_languages()
                    .into_iter()
                    .find(|def| def.id == "python")
                    .map(|mut def| {
                        def.id = "crystal".into();
                        def.label = "Crystal".into();
                        def.extension = "rb".into();
                        def
                    })
                    .expect("python definition")
            },
        )
        .expect("custom language");
        let script = create(&db, "tool", &language.id);

        let file = dir.path().join("tool.json");
        ScriptsService::export_package(&db, script.id, &file, false).expect("export");

        // 换一台「机器」：库里没有这种语言，按包里的定义建出来
        let (_other_dir, other_db) = test_db();
        let imported = ScriptsService::import_file(&other_db, &file, None).expect("import");
        assert_eq!(imported.language_id, "crystal");
        let restored = LanguageService::get(&other_db, "crystal").expect("language created");
        assert!(
            restored.default_program.is_empty(),
            "absolute program is not exported"
        );
        assert_eq!(restored.extension, "rb");
    }

    #[test]
    fn code_file_is_imported_by_extension_and_bom_is_stripped() {
        let (dir, db) = test_db();
        let file = dir.path().join("hello.ps1");
        std::fs::write(&file, "\u{feff}Write-Output hi\r\n").expect("write");
        let imported = ScriptsService::import_file(&db, &file, None).expect("import");
        assert_eq!(imported.name, "hello");
        assert_eq!(imported.language_id, "powershell");
        assert!(
            imported.body.starts_with("Write-Output"),
            "{}",
            imported.body
        );
        assert!(imported.params_schema.is_empty());
        assert_eq!(imported.description, "");

        let unknown = dir.path().join("notes.xyz");
        std::fs::write(&unknown, b"x").expect("write");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &unknown, None)),
            "scripts.import_language_unsupported"
        );

        // 认不出扩展名：指定了语言就按指定的建；指定的语言也得存在
        let picked = ScriptsService::import_file(&db, &unknown, Some("python")).expect("picked");
        assert_eq!(picked.name, "notes");
        assert_eq!(picked.language_id, "python");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &unknown, Some("nope"))),
            "scripts.language_not_found"
        );
    }

    #[test]
    fn broken_packages_are_rejected_with_a_code() {
        let (dir, db) = test_db();
        let bad = dir.path().join("bad.json");
        std::fs::write(&bad, b"{ not json").expect("write");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &bad, None)),
            "scripts.import_invalid"
        );

        std::fs::write(&bad, br#"{"format":"other","version":1}"#).expect("write");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &bad, None)),
            "scripts.import_invalid"
        );

        std::fs::write(
            &bad,
            br#"{"format":"only-mini-tool/script","version":99,"name":"x","description":"","language":{"id":"python","definition":null},"paramsSchema":[],"env":{},"body":""}"#,
        )
        .expect("write");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &bad, None)),
            "scripts.import_unsupported_version"
        );

        // 包里指了一种这台机器没有、又没带定义的语言
        std::fs::write(
            &bad,
            br#"{"format":"only-mini-tool/script","version":1,"name":"x","description":"","language":{"id":"nope","definition":null},"paramsSchema":[],"env":{},"body":""}"#,
        )
        .expect("write");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &bad, None)),
            "scripts.language_not_found"
        );

        let missing = dir.path().join("missing.json");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &missing, None)),
            "scripts.import_unreadable"
        );
    }

    #[test]
    fn pasted_package_text_imports_like_a_json_file() {
        let (_dir, db) = test_db();
        let package = r#"{"format":"only-mini-tool/script","version":1,"name":"pasted","description":"","language":{"id":"python","definition":null},"paramsSchema":[],"env":{},"body":"print(1)"}"#;
        let imported =
            ScriptsService::import_text(&db, &format!("\u{feff}{package}")).expect("import");
        assert_eq!(imported.name, "pasted");
        assert_eq!(imported.body, "print(1)");
        assert_eq!(
            code_of(ScriptsService::import_text(&db, "{ not json")),
            "scripts.import_invalid"
        );
        let big = "x".repeat(MAX_IMPORT_BYTES + 1);
        assert_eq!(
            code_of(ScriptsService::import_text(&db, &big)),
            "scripts.import_too_large"
        );
    }

    #[test]
    fn oversized_files_are_rejected_and_gbk_files_are_decoded() {
        let (dir, db) = test_db();
        let big = dir.path().join("big.py");
        std::fs::write(&big, vec![b'a'; MAX_IMPORT_BYTES + 1]).expect("write");
        assert_eq!(
            code_of(ScriptsService::import_file(&db, &big, None)),
            "scripts.import_too_large"
        );

        // 旧脚本常是 GBK：解得开就导入，不要求用户先转码
        let (gbk, _, _) = encoding_rs::GB18030.encode("print('中文')\n");
        let legacy = dir.path().join("legacy.py");
        std::fs::write(&legacy, &gbk).expect("write");
        let imported = ScriptsService::import_file(&db, &legacy, None).expect("import gbk");
        assert_eq!(imported.body, "print('中文')\n");
        // 语言定义里的参数模块类型只是顺带确认内置语言确实在库里
        assert_eq!(
            LanguageService::get(&db, "python")
                .expect("python")
                .params_module,
            ModuleKind::Python
        );
    }
}
