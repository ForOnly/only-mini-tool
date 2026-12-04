use std::collections::HashMap;

use rusqlite::{params, Connection};

use crate::domain::ScriptRunRecord;
use crate::errors::AppError;

/// 每个脚本保留的运行记录条数（插入后裁剪旧记录，防止无限增长）。
pub const KEEP_PER_SCRIPT: usize = 100;

/// 新增一条运行记录所需的内容。
pub struct NewScriptRun {
    pub duration_ms: u64,
    pub status: crate::domain::ScriptRunStatus,
    pub exit_code: Option<i32>,
    pub venv_ref: Option<String>,
    pub command: String,
    pub params: HashMap<String, String>,
}

pub struct ScriptRunsRepo;

impl ScriptRunsRepo {
    /// 插入并裁剪该脚本的旧记录，返回落库后的记录。
    /// 开始时间由 SQLite 按「此刻 − 耗时」算出，与 `datetime('now')` 同格式，列表排序直接比较字符串。
    pub fn insert(
        conn: &Connection,
        script_id: i64,
        run: &NewScriptRun,
    ) -> Result<ScriptRunRecord, AppError> {
        let params_json =
            serde_json::to_string(&run.params).map_err(|e| AppError::InternalError {
                message: format!("serialize run params: {e}"),
            })?;
        let duration_secs = (run.duration_ms + 500) / 1000;
        conn.execute(
            "INSERT INTO script_runs
                 (script_id, started_at, duration_ms, status, exit_code, venv_ref, command, params_json)
             VALUES (?1, datetime('now', printf('-%d seconds', ?2)), ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                script_id,
                i64::try_from(duration_secs).unwrap_or(i64::MAX),
                i64::try_from(run.duration_ms).unwrap_or(i64::MAX),
                run.status.as_str(),
                run.exit_code,
                run.venv_ref,
                run.command,
                params_json,
            ],
        )
        .map_err(|e| AppError::DbError {
            message: e.to_string(),
        })?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "DELETE FROM script_runs
             WHERE script_id = ?1 AND id NOT IN (
                 SELECT id FROM script_runs WHERE script_id = ?1 ORDER BY id DESC LIMIT ?2)",
            params![script_id, KEEP_PER_SCRIPT as i64],
        )
        .map_err(|e| AppError::DbError {
            message: e.to_string(),
        })?;
        Self::get(conn, id)?.ok_or_else(|| AppError::InternalError {
            message: "run record vanished right after insert".into(),
        })
    }

    /// 某脚本的运行记录，新的在前。
    pub fn list(conn: &Connection, script_id: i64) -> Result<Vec<ScriptRunRecord>, AppError> {
        let mut stmt = conn
            .prepare(
                "SELECT id, script_id, started_at, duration_ms, status, exit_code, venv_ref,
                        command, params_json
                 FROM script_runs WHERE script_id = ?1 ORDER BY id DESC",
            )
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let rows = stmt
            .query_map([script_id], row_to_record)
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

    fn get(conn: &Connection, id: i64) -> Result<Option<ScriptRunRecord>, AppError> {
        use rusqlite::OptionalExtension;
        conn.query_row(
            "SELECT id, script_id, started_at, duration_ms, status, exit_code, venv_ref,
                    command, params_json
             FROM script_runs WHERE id = ?1",
            [id],
            row_to_record,
        )
        .optional()
        .map_err(|e| AppError::DbError {
            message: e.to_string(),
        })
    }

    /// 删除单条（不存在视为已删除）。
    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        conn.execute("DELETE FROM script_runs WHERE id = ?1", [id])
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        Ok(())
    }

    pub fn clear(conn: &Connection, script_id: i64) -> Result<(), AppError> {
        conn.execute("DELETE FROM script_runs WHERE script_id = ?1", [script_id])
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        Ok(())
    }
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScriptRunRecord> {
    let status: String = row.get(4)?;
    let params_json: String = row.get(8)?;
    Ok(ScriptRunRecord {
        id: row.get(0)?,
        script_id: row.get(1)?,
        started_at: row.get(2)?,
        duration_ms: u64::try_from(row.get::<_, i64>(3)?).unwrap_or(0),
        // 库里的状态串由本模块写入；不认识时按失败处理，不让一条坏记录拖垮整个列表
        status: crate::domain::ScriptRunStatus::parse(&status)
            .unwrap_or(crate::domain::ScriptRunStatus::Failed),
        exit_code: row.get(5)?,
        venv_ref: row.get(6)?,
        command: row.get(7)?,
        params: serde_json::from_str(&params_json).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ScriptRunStatus;
    use crate::infrastructure::database::migrations::run_migrations;

    fn conn() -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        run_migrations(&conn).expect("run migrations");
        conn
    }

    fn run(status: ScriptRunStatus) -> NewScriptRun {
        NewScriptRun {
            duration_ms: 1500,
            status,
            exit_code: Some(0),
            venv_ref: Some("dev".into()),
            command: "python demo.py".into(),
            params: HashMap::from([("limit".to_string(), "10".to_string())]),
        }
    }

    #[test]
    fn insert_list_roundtrip_newest_first() {
        let conn = conn();
        let first =
            ScriptRunsRepo::insert(&conn, 1, &run(ScriptRunStatus::Completed)).expect("insert");
        ScriptRunsRepo::insert(&conn, 1, &run(ScriptRunStatus::Failed)).expect("insert");
        ScriptRunsRepo::insert(&conn, 2, &run(ScriptRunStatus::Cancelled)).expect("insert other");

        let list = ScriptRunsRepo::list(&conn, 1).expect("list");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].status, ScriptRunStatus::Failed, "newest first");
        assert_eq!(list[1].id, first.id);
        assert_eq!(list[1].status, ScriptRunStatus::Completed);
        assert_eq!(list[1].duration_ms, 1500);
        assert_eq!(list[1].venv_ref.as_deref(), Some("dev"));
        assert_eq!(list[1].params["limit"], "10");
        // 与 datetime('now') 同格式（UTC），列表排序才能直接比较字符串
        assert_eq!(first.started_at.len(), 19);
        assert!(
            first.started_at.starts_with("20"),
            "got: {}",
            first.started_at
        );
    }

    #[test]
    fn keeps_only_latest_per_script() {
        let conn = conn();
        for _ in 0..(KEEP_PER_SCRIPT + 5) {
            ScriptRunsRepo::insert(&conn, 7, &run(ScriptRunStatus::Completed)).expect("insert");
        }
        ScriptRunsRepo::insert(&conn, 8, &run(ScriptRunStatus::Completed)).expect("insert other");
        assert_eq!(
            ScriptRunsRepo::list(&conn, 7).expect("list").len(),
            KEEP_PER_SCRIPT
        );
        assert_eq!(ScriptRunsRepo::list(&conn, 8).expect("list").len(), 1);
    }

    #[test]
    fn delete_and_clear() {
        let conn = conn();
        let a = ScriptRunsRepo::insert(&conn, 1, &run(ScriptRunStatus::Completed)).expect("insert");
        ScriptRunsRepo::insert(&conn, 1, &run(ScriptRunStatus::Completed)).expect("insert");
        ScriptRunsRepo::delete(&conn, a.id).expect("delete");
        assert_eq!(ScriptRunsRepo::list(&conn, 1).expect("list").len(), 1);
        ScriptRunsRepo::delete(&conn, 9999).expect("delete missing is idempotent");
        ScriptRunsRepo::clear(&conn, 1).expect("clear");
        assert!(ScriptRunsRepo::list(&conn, 1).expect("list").is_empty());
    }
}
