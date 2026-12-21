//! 数据库迁移：SQL 文件按版本顺序执行，每个版本一个事务。版本可以带一段 Rust 数据转换
//! （读文件系统、把旧数据转成新结构的行），与 DDL 同一事务，失败整体回滚。
//! 数据转换经 repository 写行，不另写一套 SQL。

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::{built_in_languages, program_key, split_args};
use crate::errors::AppError;
use crate::infrastructure::process::{first_on_path, git_bash};
use crate::repository::languages::LanguagesRepo;
use crate::repository::runtimes::RuntimesRepo;
use crate::repository::settings::SettingsRepo;

/// 与 DDL 同事务执行的数据转换，拿到的是事务连接和数据目录。
type ConvertFn = fn(&Connection, &Path) -> Result<(), AppError>;

struct Migration {
    version: i32,
    sql: &'static str,
    /// 需要读文件系统的数据转换
    convert: Option<ConvertFn>,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../../../migrations/001_settings.sql"),
        convert: None,
    },
    Migration {
        version: 2,
        sql: include_str!("../../../migrations/002_settings_pk_audit.sql"),
        convert: None,
    },
    Migration {
        version: 3,
        sql: include_str!("../../../migrations/003_scripts.sql"),
        convert: None,
    },
    Migration {
        version: 4,
        sql: include_str!("../../../migrations/004_script_venv.sql"),
        convert: None,
    },
    Migration {
        version: 5,
        sql: include_str!("../../../migrations/005_script_runs.sql"),
        convert: None,
    },
    Migration {
        version: 6,
        sql: include_str!("../../../migrations/006_script_languages.sql"),
        convert: Some(convert_v6),
    },
    Migration {
        version: 7,
        sql: include_str!("../../../migrations/007_ocr_history.sql"),
        convert: None,
    },
    Migration {
        version: 8,
        sql: include_str!("../../../migrations/008_runtime_health.sql"),
        convert: Some(convert_v8),
    },
];

fn db(error: rusqlite::Error) -> AppError {
    AppError::DbError {
        message: error.to_string(),
    }
}

fn current_version(conn: &Connection) -> Result<i32, AppError> {
    let exists: bool = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_version'",
            [],
            |_| Ok(()),
        )
        .optional()
        .map_err(db)?
        .is_some();

    if !exists {
        return Ok(0);
    }

    conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )
    .map_err(db)
}

/// `data_dir`：应用数据目录，只供需要读文件的数据转换使用。
pub fn run_migrations(conn: &Connection, data_dir: &Path) -> Result<(), AppError> {
    apply_migrations(conn, MIGRATIONS, data_dir)
}

fn apply_migrations(
    conn: &Connection,
    migrations: &[Migration],
    data_dir: &Path,
) -> Result<(), AppError> {
    let mut version = current_version(conn)?;
    for migration in migrations {
        if migration.version <= version {
            continue;
        }
        // SQL、数据转换与版本登记同一事务：中途失败整体回滚，不会留下改了一半的表结构或数据
        let tx = conn
            .unchecked_transaction()
            .map_err(|error| AppError::DbError {
                message: format!("migration {} failed to begin: {error}", migration.version),
            })?;
        tx.execute_batch(migration.sql)
            .map_err(|error| AppError::DbError {
                message: format!("migration {} failed: {error}", migration.version),
            })?;
        if let Some(convert) = migration.convert {
            convert(&tx, data_dir).map_err(|error| AppError::DbError {
                message: format!(
                    "migration {} data conversion failed: {error}",
                    migration.version
                ),
            })?;
        }
        tx.execute(
            "INSERT OR IGNORE INTO schema_version (version, applied_at) VALUES (?1, datetime('now'))",
            [migration.version],
        )
        .map_err(|error| AppError::DbError {
            message: format!("record migration {}: {error}", migration.version),
        })?;
        tx.commit().map_err(|error| AppError::DbError {
            message: format!("commit migration {}: {error}", migration.version),
        })?;
        version = migration.version;
    }
    Ok(())
}

/// v8 扩充的内置语言。只补这几种：用户删掉的旧内置语言不借升级复活。
const V8_BUILT_INS: &[&str] = &["ruby", "php", "perl", "r"];

/// v8 数据转换：补上这次扩充的内置语言，并像 v6 那样各给一个默认运行时。
/// 全新数据库在 v6 已经写全；已有同 id 的自定义语言原样保留。
fn convert_v8(conn: &Connection, _data_dir: &Path) -> Result<(), AppError> {
    for def in built_in_languages()
        .into_iter()
        .filter(|def| V8_BUILT_INS.contains(&def.id.as_str()))
    {
        if LanguagesRepo::get(conn, &def.id)?.is_some() {
            continue;
        }
        LanguagesRepo::insert(conn, &def)?;
        let (program, args) = seed_program(&def, None)?;
        let created = RuntimesRepo::insert(
            conn,
            &RuntimesRepo::unique_name(conn, &def.label)?,
            &def.id,
            &program,
            &args,
        )?;
        RuntimesRepo::set_default(conn, &def.id, Some(created))?;
    }
    Ok(())
}

/// v6 数据转换：写入内置语言与默认运行时，再把旧的 Python 路径、venv 绑定转成运行时行。
/// 迁移之后运行时以库里的行为准，这段只执行一次。
fn convert_v6(conn: &Connection, data_dir: &Path) -> Result<(), AppError> {
    // 旧的全局 Python 路径成为 Python 的默认运行时
    let python_path = legacy_setting(conn, "scripts.python_path")?;
    // (程序路径小写, 运行时 id)：程序相同的旧 venv 复用已有的行，不给同一个解释器建两个运行时
    let mut programs: Vec<(String, i64)> = Vec::new();
    let mut python_default_id = 0;
    for def in built_in_languages() {
        LanguagesRepo::insert(conn, &def)?;
        let (program, args) = seed_program(&def, python_path.as_deref())?;
        let id = RuntimesRepo::insert(conn, &def.label, &def.id, &program, &args)?;
        RuntimesRepo::set_default(conn, &def.id, Some(id))?;
        if def.id == "python" {
            python_default_id = id;
        }
        programs.push((program_key(&program), id));
    }
    let default_workspace = legacy_setting(conn, "scripts.default_workspace")?;

    // 旧的 venv → 运行时：托管目录下的命名 venv 与默认 workspace 下的 .venv
    let mut legacy: Vec<LegacyVenv> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(data_dir.join("venvs")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() && is_legacy_venv_name(&name) {
                add_legacy_venv(conn, &mut programs, &mut legacy, &name, &entry.path())?;
            }
        }
    }
    if let Some(workspace) = &default_workspace {
        add_legacy_venv(
            conn,
            &mut programs,
            &mut legacy,
            ".venv",
            &Path::new(workspace).join(".venv"),
        )?;
    }

    let global = legacy_setting(conn, "scripts.venv")?;
    let global_runtime = global
        .as_deref()
        .and_then(|name| legacy.iter().find(|l| l.name == name))
        .map(|l| l.runtime_id);

    // 旧的解析链：绑定 > 全局启用 > 生效 cwd 下的 .venv > 全局 Python。逐个脚本按这条链
    // 算出它实际在用的 venv，变成显式绑定
    let mut stmt = conn
        .prepare("SELECT id, venv_name, workspace_path FROM scripts")
        .map_err(db)?;
    let scripts = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(db)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db)?;
    drop(stmt);
    for (id, venv, workspace) in scripts {
        let runtime_id = match venv.as_deref() {
            // 绑定的 venv 已不存在：原先不经全局启用、直接落到全局 Python。全局启用着的话
            // 显式绑到那个 Python 上，保持原样
            Some(name) => match legacy.iter().find(|l| l.name == name) {
                Some(found) => Some(found.runtime_id),
                None if global_runtime.is_some() => Some(python_default_id),
                None => None,
            },
            // 未绑定的脚本：全局启用的 venv 迁移后就是 Python 的默认运行时，不用逐个绑；
            // 否则看它生效 cwd 下的 .venv
            None if global_runtime.is_some() => None,
            None => workspace_venv_runtime(
                conn,
                &mut programs,
                workspace.as_deref().or(default_workspace.as_deref()),
                default_workspace.as_deref(),
            )?,
        };
        conn.execute(
            "UPDATE scripts SET language_id = 'python', runtime_id = ?1 WHERE id = ?2",
            params![runtime_id, id],
        )
        .map_err(db)?;
    }

    // 「设为默认」的命名 venv 成为 Python 的默认运行时
    if let Some(id) = global_runtime {
        RuntimesRepo::set_default(conn, "python", Some(id))?;
    }

    conn.execute(
        "DELETE FROM settings WHERE key IN ('scripts.python_path', 'scripts.venv')",
        [],
    )
    .map_err(db)?;
    conn.execute_batch("ALTER TABLE scripts DROP COLUMN venv_name;")
        .map_err(db)?;
    Ok(())
}

/// 脚本生效 cwd 下的 `.venv`：原先未绑定的脚本会悄悄用它，这里变成一条显式绑定。
/// 默认 workspace 下的 `.venv` 复用已登记的运行时；脚本自己的 workspace 另建一个，
/// 名字带 workspace 的目录名。没有 `.venv` 返回 None——迁移后用 Python 的默认运行时，
/// 原先这种情况下用的也是全局 Python。
fn workspace_venv_runtime(
    conn: &Connection,
    programs: &mut Vec<(String, i64)>,
    workspace: Option<&str>,
    default_workspace: Option<&str>,
) -> Result<Option<i64>, AppError> {
    let workspace = workspace.map(str::trim).filter(|s| !s.is_empty());
    let Some(program) = workspace.and_then(|ws| venv_python(&Path::new(ws).join(".venv"))) else {
        return Ok(None);
    };
    let key = program_key(&program);
    if let Some((_, id)) = programs.iter().find(|(p, _)| *p == key) {
        return Ok(Some(*id));
    }
    let folder = workspace
        .and_then(|ws| Path::new(ws).file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder: String = folder.chars().take(48).collect();
    let name = if workspace == default_workspace.map(str::trim) {
        ".venv".to_string()
    } else {
        format!(".venv ({folder})")
    };
    let id = RuntimesRepo::insert(
        conn,
        &RuntimesRepo::unique_name(conn, &name)?,
        "python",
        &program,
        &[],
    )?;
    programs.push((key, id));
    Ok(Some(id))
}

struct LegacyVenv {
    /// 旧的 venv 引用（目录名，或默认 workspace 下的 `.venv`）
    name: String,
    runtime_id: i64,
}

/// 内置语言的默认运行时用什么程序：PowerShell 与 Bash 在 PATH 上找更合适的可执行文件，
/// 找不到用内置值。
fn seed_program(
    def: &crate::domain::LanguageDef,
    python_path: Option<&str>,
) -> Result<(String, Vec<String>), AppError> {
    let found = |path: Option<PathBuf>| {
        path.map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| def.default_program.clone())
    };
    let program = match def.id.as_str() {
        "python" => python_path
            .map(str::to_string)
            .unwrap_or_else(|| def.default_program.clone()),
        "powershell" => found(first_on_path("pwsh.exe")),
        "bash" => found(git_bash()),
        _ => def.default_program.clone(),
    };
    let args = split_args(&def.default_args)?;
    Ok((program, args))
}

fn legacy_setting(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(SettingsRepo::get(conn, key)?.filter(|value| !value.trim().is_empty()))
}

/// 旧的 venv 名称白名单；过不了的目录（如改名到一半的 `x.removing-…`）当初就不在管理范围内。
fn is_legacy_venv_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// venv 根目录下的 python（venv 的平台布局）；不是 venv 返回 None。
fn venv_python(root: &Path) -> Option<String> {
    let candidate = if cfg!(windows) {
        root.join("Scripts").join("python.exe")
    } else {
        root.join("bin").join("python")
    };
    candidate
        .is_file()
        .then(|| candidate.to_string_lossy().into_owned())
}

/// 把一个旧 venv 登记成 Python 运行时，程序相同的复用已有的行。
fn add_legacy_venv(
    conn: &Connection,
    programs: &mut Vec<(String, i64)>,
    legacy: &mut Vec<LegacyVenv>,
    name: &str,
    root: &Path,
) -> Result<(), AppError> {
    let Some(program) = venv_python(root) else {
        return Ok(());
    };
    let key = program_key(&program);
    let runtime_id = match programs.iter().find(|(p, _)| *p == key) {
        Some((_, id)) => *id,
        None => {
            let unique = RuntimesRepo::unique_name(conn, name)?;
            let id = RuntimesRepo::insert(conn, &unique, "python", &program, &[])?;
            programs.push((key, id));
            id
        }
    };
    legacy.push(LegacyVenv {
        name: name.to_string(),
        runtime_id,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &str = "CREATE TABLE schema_version (version INTEGER PRIMARY KEY, \
        applied_at TEXT NOT NULL DEFAULT (datetime('now'))); \
        CREATE TABLE t (id INTEGER PRIMARY KEY);";
    const V2_BROKEN: &str =
        "CREATE TABLE half (id INTEGER PRIMARY KEY); INSERT INTO no_such_table VALUES (1);";
    const V2_FIXED: &str = "CREATE TABLE half (id INTEGER PRIMARY KEY);";

    fn table_exists(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1",
            [name],
            |_| Ok(()),
        )
        .optional()
        .expect("query sqlite_master")
        .is_some()
    }

    fn columns(conn: &Connection, table: &str) -> Vec<String> {
        conn.prepare(&format!("PRAGMA table_info({table})"))
            .expect("table_info")
            .query_map([], |row| row.get::<_, String>(1))
            .expect("columns")
            .map(Result::unwrap)
            .collect()
    }

    fn temp_dir() -> crate::test_support::TempDir {
        crate::test_support::TempDir::new("mig")
    }

    /// 造一个 venv 目录布局：`<root>/Scripts/python.exe`（非 Windows 为 `bin/python`）。
    fn fake_venv(root: &Path) -> PathBuf {
        let python = if cfg!(windows) {
            root.join("Scripts").join("python.exe")
        } else {
            root.join("bin").join("python")
        };
        std::fs::create_dir_all(python.parent().expect("parent")).expect("create venv bin dir");
        std::fs::write(&python, b"").expect("create python stub");
        python
    }

    fn setting(conn: &Connection, key: &str) -> Option<String> {
        SettingsRepo::get(conn, key).expect("setting")
    }

    fn runtime_id_of(conn: &Connection, script: &str) -> Option<i64> {
        conn.query_row(
            "SELECT runtime_id FROM scripts WHERE name = ?1",
            [script],
            |row| row.get(0),
        )
        .expect("script")
    }

    /// 停在 v5 的库：旧的 Python 路径、六个脚本与一条带 venv_ref 的历史。
    /// 默认 workspace 是 `<dir>/ws`，下面有 `.venv`。脚本：a 绑 `.venv`、b 绑 dev、c 未绑（跟随默认
    /// workspace，暗中用它的 `.venv`）、d 绑了不存在的 venv、e 有自己的 workspace 但没有 `.venv`、
    /// f 有自己的 workspace 且下面有 `.venv`。
    fn v5_db(dir: &Path) -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        apply_migrations(&conn, &MIGRATIONS[..5], dir).expect("migrate to v5");
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('scripts.python_path', 'C:/py/python.exe'),
                ('scripts.default_workspace', ?1), ('scripts.env_prefix', 'PFX_')",
            [dir.join("ws").to_string_lossy()],
        )
        .expect("insert legacy settings");
        conn.execute(
            "INSERT INTO scripts (name, description, body, venv_name, workspace_path) VALUES
                ('a', 'd', 'print(1)', '.venv', NULL), ('b', 'd', 'print(2)', 'dev', NULL),
                ('c', 'd', 'print(3)', NULL, NULL), ('d', 'd', 'print(4)', 'ghost', NULL),
                ('e', 'd', 'print(5)', NULL, ?1), ('f', 'd', 'print(6)', NULL, ?2)",
            [
                dir.join("nows").to_string_lossy(),
                dir.join("fws").to_string_lossy(),
            ],
        )
        .expect("insert legacy scripts");
        conn.execute_batch(
            "INSERT INTO script_runs (script_id, started_at, duration_ms, status, exit_code,
                venv_ref, command, params_json)
             VALUES (1, '2026-01-01 00:00:00', 1, 'completed', 0, '.venv', 'python a.py', '{}');",
        )
        .expect("insert legacy run");
        conn
    }

    fn named<'a>(
        runtimes: &'a [crate::domain::RuntimeDto],
        name: &str,
    ) -> &'a crate::domain::RuntimeDto {
        runtimes
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("runtime {name:?} must exist"))
    }

    #[test]
    fn failed_migration_rolls_back_and_can_resume() {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        let broken = [
            Migration {
                version: 1,
                sql: V1,
                convert: None,
            },
            Migration {
                version: 2,
                sql: V2_BROKEN,
                convert: None,
            },
        ];
        assert!(
            apply_migrations(&conn, &broken, Path::new("")).is_err(),
            "broken migration must fail"
        );

        assert_eq!(current_version(&conn).expect("version"), 1);
        assert!(
            !table_exists(&conn, "half"),
            "statements before the failure must be rolled back"
        );

        let fixed = [
            Migration {
                version: 1,
                sql: V1,
                convert: None,
            },
            Migration {
                version: 2,
                sql: V2_FIXED,
                convert: None,
            },
        ];
        apply_migrations(&conn, &fixed, Path::new("")).expect("resume after failure");
        assert_eq!(current_version(&conn).expect("version"), 2);
        assert!(table_exists(&conn, "half"));
    }

    #[test]
    fn failed_data_conversion_rolls_back_schema_too() {
        fn boom(_: &Connection, _: &Path) -> Result<(), AppError> {
            Err(AppError::DbError {
                message: "boom".into(),
            })
        }
        let conn = Connection::open_in_memory().expect("open in-memory db");
        let migrations = [Migration {
            version: 1,
            sql: V1,
            convert: Some(boom),
        }];
        assert!(apply_migrations(&conn, &migrations, Path::new("")).is_err());
        assert_eq!(current_version(&conn).expect("version"), 0);
        assert!(
            !table_exists(&conn, "t"),
            "DDL before the failing conversion is rolled back"
        );
    }

    #[test]
    fn upgrade_from_v4_drops_dead_columns_and_keeps_scripts() {
        let dir = temp_dir();
        let conn = Connection::open_in_memory().expect("open in-memory db");
        apply_migrations(&conn, &MIGRATIONS[..4], &dir).expect("migrate to v4");
        conn.execute_batch(
            "INSERT INTO scripts (name, description, language, body, interpreter_path, \
             args_template_json) VALUES ('legacy', 'd', 'python', 'print(1)', \
             'C:/old/python.exe', '{\"before\":[\"-u\"],\"after\":[]}');",
        )
        .expect("insert legacy script with dead columns filled");

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate to v6");

        let scripts_columns = columns(&conn, "scripts");
        for dead in [
            "language",
            "interpreter_path",
            "args_template_json",
            "venv_name",
        ] {
            assert!(
                !scripts_columns.contains(&dead.to_string()),
                "{dead} must be dropped"
            );
        }

        // 存量脚本不受影响
        let (name, body, language_id): (String, String, String) = conn
            .query_row("SELECT name, body, language_id FROM scripts", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .expect("legacy row survives");
        assert_eq!((name.as_str(), body.as_str()), ("legacy", "print(1)"));
        assert_eq!(language_id, "python");

        assert!(table_exists(&conn, "script_runs"));
        conn.execute(
            "INSERT INTO script_runs (script_id, started_at, duration_ms, status, exit_code, \
             command, params_json) VALUES (1, '2026-12-04 00:00:00', 12, 'completed', 0, \
             'python legacy.py', '{}')",
            [],
        )
        .expect("insert run");
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM script_runs", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count, 1);
    }

    #[test]
    fn upgrade_from_v5_converts_venv_chain() {
        let dir = temp_dir();
        let ws_venv = fake_venv(&dir.join("ws").join(".venv"));
        let dev_venv = fake_venv(&dir.join("venvs").join("dev"));
        let fws_venv = fake_venv(&dir.join("fws").join(".venv"));
        fake_venv(&dir.join("venvs").join("bad.name")); // 过不了旧名称白名单
        std::fs::create_dir_all(dir.join("venvs").join("empty")).expect("empty dir"); // 没有 python
        std::fs::create_dir_all(dir.join("nows")).expect("workspace without venv");
        let conn = v5_db(&dir);

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate to v6");

        let languages = LanguagesRepo::list(&conn).expect("languages");
        assert_eq!(languages.len(), built_in_languages().len());
        assert!(languages.iter().all(|l| l.built_in));

        let runtimes = RuntimesRepo::list(&conn).expect("runtimes");
        assert_eq!(named(&runtimes, "Python").program, "C:/py/python.exe");
        assert!(named(&runtimes, "Python").is_default);
        assert_eq!(Path::new(&named(&runtimes, ".venv").program), ws_venv);
        assert_eq!(Path::new(&named(&runtimes, "dev").program), dev_venv);
        assert!(!named(&runtimes, ".venv").is_default);
        for skipped in ["ghost", "bad.name", "empty"] {
            assert!(
                !runtimes.iter().any(|r| r.name == skipped),
                "{skipped} must not become a runtime"
            );
        }
        // 六种语言各有一个默认运行时
        for language in &languages {
            assert!(
                RuntimesRepo::default_for(&conn, &language.id)
                    .expect("default")
                    .is_some(),
                "{} has no default runtime",
                language.id
            );
        }

        assert_eq!(
            runtime_id_of(&conn, "a"),
            Some(named(&runtimes, ".venv").id)
        );
        assert_eq!(runtime_id_of(&conn, "b"), Some(named(&runtimes, "dev").id));
        // 未绑定的脚本原先暗中用默认 workspace 的 .venv：绑定补成显式的
        assert_eq!(
            runtime_id_of(&conn, "c"),
            Some(named(&runtimes, ".venv").id)
        );
        assert_eq!(
            runtime_id_of(&conn, "d"),
            None,
            "dangling binding is cleared"
        );
        // 自己的 workspace 下没有 .venv：继续跟随默认
        assert_eq!(runtime_id_of(&conn, "e"), None);
        // 自己的 workspace 下有 .venv：另建一个运行时绑上
        let fws = named(&runtimes, ".venv (fws)");
        assert_eq!(Path::new(&fws.program), fws_venv);
        assert_eq!(runtime_id_of(&conn, "f"), Some(fws.id));

        let scripts_columns = columns(&conn, "scripts");
        assert!(!scripts_columns.contains(&"venv_name".to_string()));
        for column in ["pinned", "timeout_ms", "hotkey"] {
            assert!(
                scripts_columns.contains(&column.to_string()),
                "{column} column"
            );
        }
        let pinned: i64 = conn
            .query_row("SELECT pinned FROM scripts WHERE name = 'a'", [], |row| {
                row.get(0)
            })
            .expect("existing scripts default to unpinned");
        assert_eq!(pinned, 0);
        let runs_columns = columns(&conn, "script_runs");
        assert!(runs_columns.contains(&"runtime_ref".to_string()));
        assert!(runs_columns.contains(&"run_id".to_string()));
        assert!(!runs_columns.contains(&"venv_ref".to_string()));
        let runtime_ref: Option<String> = conn
            .query_row("SELECT runtime_ref FROM script_runs", [], |row| row.get(0))
            .expect("renamed column keeps data");
        assert_eq!(runtime_ref.as_deref(), Some(".venv"));

        assert_eq!(setting(&conn, "scripts.python_path"), None);
        assert_eq!(setting(&conn, "scripts.venv"), None);
        assert_eq!(
            setting(&conn, "scripts.env_prefix").as_deref(),
            Some("PFX_")
        );
    }

    #[test]
    fn globally_enabled_venv_becomes_python_default() {
        let dir = temp_dir();
        fake_venv(&dir.join("venvs").join("dev"));
        let conn = v5_db(&dir);
        SettingsRepo::set(&conn, "scripts.venv", "dev").expect("enable globally");

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate to v6");

        let runtimes = RuntimesRepo::list(&conn).expect("runtimes");
        assert!(named(&runtimes, "dev").is_default);
        assert!(!named(&runtimes, "Python").is_default);
    }

    #[test]
    fn legacy_venv_sharing_python_path_is_reused() {
        let dir = temp_dir();
        let ws_venv = fake_venv(&dir.join("ws").join(".venv"));
        let conn = v5_db(&dir);
        // 设置里存的写法可能和从 venv 目录拼出来的不同（斜杠方向），同一个解释器仍要认出来
        let native = ws_venv.to_string_lossy().into_owned();
        let forward_slashes = native.replace('\\', "/");
        let stored = if cfg!(windows) {
            forward_slashes.as_str()
        } else {
            native.as_str()
        };
        SettingsRepo::set(&conn, "scripts.python_path", stored)
            .expect("point python path at the workspace venv");

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate to v6");

        let runtimes = RuntimesRepo::list(&conn).expect("runtimes");
        assert!(
            !runtimes.iter().any(|r| r.name == ".venv"),
            "same program reuses the default row"
        );
        assert_eq!(
            runtimes
                .iter()
                .filter(|r| Path::new(&r.program) == ws_venv)
                .count(),
            1
        );
        assert_eq!(
            runtime_id_of(&conn, "a"),
            Some(named(&runtimes, "Python").id)
        );
    }

    #[test]
    fn dangling_binding_stays_on_global_python_even_with_global_venv() {
        let dir = temp_dir();
        fake_venv(&dir.join("venvs").join("dev"));
        let conn = v5_db(&dir);
        SettingsRepo::set(&conn, "scripts.venv", "dev").expect("enable globally");

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate to v6");

        let runtimes = RuntimesRepo::list(&conn).expect("runtimes");
        // d 绑的 venv 已不存在：原先不经全局启用、直接用全局 Python，迁移后保持
        assert_eq!(
            runtime_id_of(&conn, "d"),
            Some(named(&runtimes, "Python").id)
        );
        // 未绑定的脚本原先用全局启用的 venv：迁移后它就是 Python 的默认运行时，不用绑
        assert_eq!(runtime_id_of(&conn, "c"), None);
        assert_eq!(runtime_id_of(&conn, "f"), None);
    }

    #[test]
    fn legacy_venv_named_like_a_seeded_runtime_gets_a_suffix() {
        let dir = temp_dir();
        fake_venv(&dir.join("venvs").join("python"));
        let conn = v5_db(&dir);
        SettingsRepo::set(&conn, "scripts.venv", "python").expect("enable globally");

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate to v6");

        let runtimes = RuntimesRepo::list(&conn).expect("runtimes");
        assert_eq!(named(&runtimes, "Python").program, "C:/py/python.exe");
        assert!(named(&runtimes, "python (1)").is_default);
    }

    #[test]
    fn fresh_database_gets_built_in_languages_and_one_default_runtime_each() {
        let dir = temp_dir();
        let conn = Connection::open_in_memory().expect("open in-memory db");

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate a fresh database");

        let languages = LanguagesRepo::list(&conn).expect("languages");
        assert_eq!(languages.len(), built_in_languages().len());
        let runtimes = RuntimesRepo::list(&conn).expect("runtimes");
        assert_eq!(runtimes.len(), languages.len());
        assert_eq!(named(&runtimes, "Python").program, "python");
        for language in &languages {
            let default = RuntimesRepo::default_for(&conn, &language.id).expect("default");
            let default = default.unwrap_or_else(|| panic!("{} has no default", language.id));
            assert!(!default.program.is_empty(), "{}", language.id);
            assert_eq!(
                default.args,
                split_args(&language.default_args).expect("built-in args are balanced"),
                "{}",
                language.id
            );
        }
        // PowerShell 与批处理的默认运行时带着固定的前缀参数
        assert_eq!(
            named(&runtimes, "PowerShell").args,
            vec!["-NoProfile".to_string(), "-File".to_string()]
        );
        assert_eq!(
            named(&runtimes, "Batch").args,
            vec!["/d".to_string(), "/s".to_string(), "/c".to_string()]
        );
        let scripts: i64 = conn
            .query_row("SELECT COUNT(*) FROM scripts", [], |row| row.get(0))
            .expect("count");
        assert_eq!(scripts, 0);
    }

    #[test]
    fn upgrade_from_v6_adds_the_ocr_history_table() {
        let dir = temp_dir();
        let conn = Connection::open_in_memory().expect("open in-memory db");
        apply_migrations(&conn, &MIGRATIONS[..6], &dir).expect("migrate to v6");
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='ocr_history'",
                [],
                |row| row.get(0),
            )
            .expect("count");
        assert_eq!(exists, 0);

        apply_migrations(&conn, &MIGRATIONS[..7], &dir).expect("migrate to v7");

        let mut stmt = conn
            .prepare("PRAGMA table_info(ocr_history)")
            .expect("columns");
        let columns: Vec<String> = stmt
            .query_map([], |row| row.get(1))
            .expect("map columns")
            .map(|column| column.expect("column name"))
            .collect();
        assert_eq!(
            columns,
            [
                "id",
                "created_at",
                "source",
                "engine",
                "image_file",
                "width",
                "height",
                "text",
                "words_json",
                "duration_ms",
            ]
        );
        assert_eq!(current_version(&conn).expect("version"), 7);
    }

    #[test]
    fn upgrade_from_v7_adds_runtime_health_and_new_built_ins() {
        let dir = temp_dir();
        let conn = Connection::open_in_memory().expect("open in-memory db");
        apply_migrations(&conn, &MIGRATIONS[..7], &dir).expect("migrate to v7");
        assert!(!columns(&conn, "runtimes").contains(&"last_check_at".to_string()));

        // v7 的库里还没有这次扩充的内置语言；用户删掉的旧内置语言、同 id 的自定义语言也各留一个
        for id in ["ruby", "lua", "php"] {
            conn.execute("DELETE FROM runtimes WHERE language_id = ?1", [id])
                .expect("drop runtimes");
            conn.execute("DELETE FROM languages WHERE id = ?1", [id])
                .expect("drop language");
        }
        let mut custom = built_in_languages()
            .into_iter()
            .find(|def| def.id == "php")
            .expect("php is built in");
        custom.built_in = false;
        custom.label = "My PHP".into();
        LanguagesRepo::insert(&conn, &custom).expect("custom php");

        apply_migrations(&conn, MIGRATIONS, &dir).expect("migrate to v8");

        let cols = columns(&conn, "runtimes");
        assert_eq!(
            &cols[7..],
            ["last_check_at", "last_check_ok", "last_check_detail"]
        );
        assert_eq!(current_version(&conn).expect("version"), 8);

        // 新扩充的内置语言补回来，带着默认运行时
        let ruby = LanguagesRepo::get(&conn, "ruby")
            .expect("get")
            .expect("ruby restored");
        assert!(ruby.built_in);
        assert!(RuntimesRepo::default_for(&conn, "ruby")
            .expect("default")
            .is_some());
        // 删掉的旧内置语言不复活；自定义的同 id 语言原样保留，也不给它加默认运行时
        assert!(LanguagesRepo::get(&conn, "lua").expect("get").is_none());
        let php = LanguagesRepo::get(&conn, "php")
            .expect("get")
            .expect("custom php kept");
        assert_eq!((php.built_in, php.label.as_str()), (false, "My PHP"));
        assert!(RuntimesRepo::names_by_language(&conn, "php")
            .expect("runtimes")
            .is_empty());

        // 已有的运行时从没检查过：三列都是空
        let runtimes = RuntimesRepo::list(&conn).expect("runtimes");
        assert!(!runtimes.is_empty());
        for runtime in &runtimes {
            assert!(runtime.last_check_at.is_none(), "{}", runtime.name);
            assert!(runtime.last_check_ok.is_none(), "{}", runtime.name);
            assert!(runtime.last_check_detail.is_none(), "{}", runtime.name);
        }
    }
}
