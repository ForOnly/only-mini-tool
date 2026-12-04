use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::{
    ScriptCreate, ScriptDto, ScriptLastRun, ScriptRunStatus, ScriptSummary, ScriptUpdate,
};
use crate::errors::AppError;

pub struct ScriptsRepo;

impl ScriptsRepo {
    /// 按最近活动排序（最近一次运行或修改，新的在前），每项带最近一次运行的摘要。
    pub fn list(conn: &Connection) -> Result<Vec<ScriptSummary>, AppError> {
        let mut stmt = conn
            .prepare(
                "SELECT s.id, s.name, s.description, s.updated_at, r.status, r.started_at
                 FROM scripts s
                 LEFT JOIN script_runs r ON r.id = (
                     SELECT id FROM script_runs WHERE script_id = s.id ORDER BY id DESC LIMIT 1)
                 ORDER BY MAX(s.updated_at, COALESCE(r.started_at, '')) DESC, s.id DESC",
            )
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let rows = stmt
            .query_map([], |row| {
                let status: Option<String> = row.get(4)?;
                let started_at: Option<String> = row.get(5)?;
                let last_run = status.zip(started_at).and_then(|(status, started_at)| {
                    ScriptRunStatus::parse(&status)
                        .map(|status| ScriptLastRun { status, started_at })
                });
                Ok(ScriptSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    updated_at: row.get(3)?,
                    last_run,
                })
            })
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?);
        }
        Ok(out)
    }

    pub fn get(conn: &Connection, id: i64) -> Result<ScriptDto, AppError> {
        conn.query_row(
            "SELECT id, name, description, body, workspace_path, venv_name, env_json,
                    params_schema_json, created_at, updated_at
             FROM scripts WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                ))
            },
        )
        .optional()
        .map_err(|e| AppError::DbError {
            message: e.to_string(),
        })?
        .map(
            |(
                id,
                name,
                description,
                body,
                workspace_path,
                venv_name,
                env_json,
                params_schema_json,
                created_at,
                updated_at,
            )| {
                Ok(ScriptDto {
                    id,
                    name,
                    description,
                    body,
                    workspace_path,
                    venv_name,
                    env: parse_env_map(&env_json)?,
                    params_schema: parse_params_schema(&params_schema_json)?,
                    created_at,
                    updated_at,
                })
            },
        )
        .ok_or_else(|| AppError::NotFound {
            message: format!("script not found: {id}"),
        })?
    }

    pub fn create(conn: &Connection, payload: &ScriptCreate) -> Result<ScriptDto, AppError> {
        // name/description 已由 service 层归一化校验
        conn.execute(
            "INSERT INTO scripts (name, description, body) VALUES (?1, ?2, ?3)",
            params![payload.name, payload.description, payload.body.as_str()],
        )
        .map_err(|e| map_write_error(&e, &payload.name))?;
        let id = conn.last_insert_rowid();
        Self::get(conn, id)
    }

    pub fn update(
        conn: &Connection,
        id: i64,
        payload: &ScriptUpdate,
    ) -> Result<ScriptDto, AppError> {
        // name/description 已由 service 层归一化校验
        let env_json =
            serde_json::to_string(&payload.env).map_err(|e| AppError::InternalError {
                message: format!("serialize env: {e}"),
            })?;
        let params_schema_json =
            serde_json::to_string(&payload.params_schema).map_err(|e| AppError::InternalError {
                message: format!("serialize params_schema: {e}"),
            })?;

        let workspace = normalize_opt_path(&payload.workspace_path);

        let changed = conn
            .execute(
                "UPDATE scripts SET
                    name = ?1,
                    description = ?2,
                    body = ?3,
                    workspace_path = ?4,
                    venv_name = ?5,
                    env_json = ?6,
                    params_schema_json = ?7,
                    updated_at = datetime('now')
                 WHERE id = ?8",
                params![
                    payload.name,
                    payload.description,
                    payload.body.as_str(),
                    workspace,
                    normalize_opt_name(&payload.venv_name),
                    env_json,
                    params_schema_json,
                    id
                ],
            )
            .map_err(|e| map_write_error(&e, &payload.name))?;
        if changed == 0 {
            return Err(AppError::NotFound {
                message: format!("script not found: {id}"),
            });
        }
        Self::get(conn, id)
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        let changed = conn
            .execute("DELETE FROM scripts WHERE id = ?1", [id])
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        if changed == 0 {
            return Err(AppError::NotFound {
                message: format!("script not found: {id}"),
            });
        }
        Ok(())
    }

    /// 绑定了指定 venv 的脚本名（删除 venv 前的引用检查）。
    pub fn names_by_venv(conn: &Connection, venv: &str) -> Result<Vec<String>, AppError> {
        let mut stmt = conn
            .prepare("SELECT name FROM scripts WHERE venv_name = ?1 ORDER BY name")
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let rows = stmt
            .query_map([venv], |row| row.get::<_, String>(0))
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?);
        }
        Ok(out)
    }

    pub fn rename(conn: &Connection, id: i64, name: &str) -> Result<ScriptDto, AppError> {
        // name 已由 service 层归一化校验
        let changed = conn
            .execute(
                "UPDATE scripts SET name = ?1, updated_at = datetime('now') WHERE id = ?2",
                params![name, id],
            )
            .map_err(|e| map_write_error(&e, name))?;
        if changed == 0 {
            return Err(AppError::NotFound {
                message: format!("script not found: {id}"),
            });
        }
        Self::get(conn, id)
    }
}

fn normalize_opt_path(value: &Option<String>) -> Option<String> {
    value
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn normalize_opt_name(value: &Option<String>) -> Option<String> {
    value
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 写入失败：名称撞 UNIQUE 约束（SQLITE_CONSTRAINT_UNIQUE = 2067）转成带细节的错误，
/// 调用方不必再判断；其余交给 DbError。
/// 按 extended_code 判断而不是匹配错误文案：后者依赖 sqlite 版本措辞。
fn map_write_error(err: &rusqlite::Error, name: &str) -> AppError {
    match err {
        rusqlite::Error::SqliteFailure(e, _) if e.extended_code == 2067 => {
            AppError::coded("scripts.name_exists", name)
        }
        _ => AppError::DbError {
            message: err.to_string(),
        },
    }
}

fn parse_env_map(raw: &str) -> Result<std::collections::HashMap<String, String>, AppError> {
    if raw.trim().is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    serde_json::from_str(raw).map_err(|e| AppError::DbError {
        message: format!("invalid env_json: {e}"),
    })
}

fn parse_params_schema(raw: &str) -> Result<Vec<crate::domain::ScriptParamDef>, AppError> {
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(raw).map_err(|e| AppError::DbError {
        message: format!("invalid params_schema_json: {e}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ScriptCreate;
    use crate::infrastructure::database::migrations::run_migrations;
    use crate::repository::script_runs::{NewScriptRun, ScriptRunsRepo};
    use std::collections::HashMap;

    fn conn() -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        run_migrations(&conn).expect("run migrations");
        conn
    }

    fn create_payload(name: &str) -> ScriptCreate {
        ScriptCreate {
            name: name.into(),
            description: "d".into(),
            body: "print(1)".into(),
        }
    }

    /// 落库的 started_at = 此刻 − 耗时，所以「多久以前跑的」直接用耗时表达。
    fn run_record(age_ms: u64) -> NewScriptRun {
        NewScriptRun {
            duration_ms: age_ms,
            status: ScriptRunStatus::Failed,
            exit_code: Some(1),
            venv_ref: None,
            command: "python x.py".into(),
            params: HashMap::new(),
        }
    }

    #[test]
    fn create_get_roundtrip() {
        let conn = conn();
        let dto = ScriptsRepo::create(&conn, &create_payload("hello")).expect("create");
        assert_eq!(dto.name, "hello");
        assert_eq!(dto.body, "print(1)");
        assert!(dto.venv_name.is_none());
        let fetched = ScriptsRepo::get(&conn, dto.id).expect("get");
        assert_eq!(fetched.id, dto.id);
    }

    #[test]
    fn duplicate_name_is_coded_error() {
        let conn = conn();
        ScriptsRepo::create(&conn, &create_payload("a")).expect("first create");
        let err = ScriptsRepo::create(&conn, &create_payload("a")).expect_err("dup rejected");
        assert!(
            matches!(&err, AppError::Coded { code: "scripts.name_exists", message } if message == "a"),
            "unique violation must carry the name, got: {err:?}"
        );
    }

    #[test]
    fn update_rename_delete_missing_is_not_found() {
        let conn = conn();
        let dto = ScriptsRepo::create(&conn, &create_payload("x")).expect("create");

        let err = ScriptsRepo::delete(&conn, dto.id + 100).expect_err("delete missing");
        assert!(matches!(err, AppError::NotFound { .. }));

        let err = ScriptsRepo::rename(&conn, dto.id + 100, "y").expect_err("rename missing");
        assert!(matches!(err, AppError::NotFound { .. }));

        ScriptsRepo::delete(&conn, dto.id).expect("delete");
        let err = ScriptsRepo::get(&conn, dto.id).expect_err("get deleted");
        assert!(matches!(err, AppError::NotFound { .. }));
    }

    #[test]
    fn list_orders_by_recent_activity_and_carries_last_run() {
        let conn = conn();
        let a = ScriptsRepo::create(&conn, &create_payload("a")).expect("a");
        let b = ScriptsRepo::create(&conn, &create_payload("b")).expect("b");
        // 没有运行记录：id 大的（后建的）在前
        let names: Vec<String> = ScriptsRepo::list(&conn)
            .expect("list")
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, vec!["b".to_string(), "a".to_string()]);

        // a 一分钟前跑过、b 十分钟前跑过，修改时间都推到很早：最近跑过的 a 排到前面，并带上次运行摘要
        conn.execute("UPDATE scripts SET updated_at = '2000-01-01 00:00:00'", [])
            .expect("backdate");
        ScriptRunsRepo::insert(&conn, a.id, &run_record(60_000)).expect("run a");
        ScriptRunsRepo::insert(&conn, b.id, &run_record(600_000)).expect("run b");
        let list = ScriptsRepo::list(&conn).expect("list");
        assert_eq!(list[0].id, a.id, "ran more recently than b");
        assert_eq!(
            list[0].last_run.as_ref().map(|r| r.status),
            Some(ScriptRunStatus::Failed)
        );
        assert_eq!(
            list[0].last_run.as_ref().map(|r| r.started_at.len()),
            Some(19)
        );

        // b 刚刚改过：修改也算活动，b 回到最前
        ScriptsRepo::rename(&conn, b.id, "b2").expect("rename b");
        let list = ScriptsRepo::list(&conn).expect("list");
        assert_eq!(list[0].id, b.id);
    }

    #[test]
    fn list_last_run_absent_without_runs() {
        let conn = conn();
        ScriptsRepo::create(&conn, &create_payload("solo")).expect("create");
        let list = ScriptsRepo::list(&conn).expect("list");
        assert!(list[0].last_run.is_none());
    }
}
