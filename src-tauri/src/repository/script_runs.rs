use std::collections::HashMap;

use rusqlite::{params, Connection};

use crate::domain::ScriptRunRecord;
use crate::errors::AppError;

/// 每个脚本保留的运行记录条数（插入后裁剪旧记录，防止无限增长）。
pub const KEEP_PER_SCRIPT: usize = 100;

/// 新增一条运行记录所需的内容。
pub struct NewScriptRun {
    /// 输出快照按它存放；迁移前的旧记录没有
    pub run_id: Option<String>,
    pub duration_ms: u64,
    pub status: crate::domain::ScriptRunStatus,
    pub exit_code: Option<i32>,
    pub runtime_ref: Option<String>,
    pub command: String,
    pub params: HashMap<String, String>,
}

const COLUMNS: &str =
    "id, script_id, run_id, started_at, duration_ms, status, exit_code, runtime_ref,
                      command, params_json";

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
                 (script_id, run_id, started_at, duration_ms, status, exit_code, runtime_ref, command, params_json)
             VALUES (?1, ?2, datetime('now', printf('-%d seconds', ?3)), ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                script_id,
                run.run_id,
                i64::try_from(duration_secs).unwrap_or(i64::MAX),
                i64::try_from(run.duration_ms).unwrap_or(i64::MAX),
                run.status.as_str(),
                run.exit_code,
                run.runtime_ref,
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

    /// 某脚本的运行记录，新的在前。`has_output` 由调用方按快照文件是否存在补上。
    pub fn list(conn: &Connection, script_id: i64) -> Result<Vec<ScriptRunRecord>, AppError> {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT {COLUMNS} FROM script_runs WHERE script_id = ?1 ORDER BY id DESC"
            ))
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

    pub fn get(conn: &Connection, id: i64) -> Result<Option<ScriptRunRecord>, AppError> {
        use rusqlite::OptionalExtension;
        conn.query_row(
            &format!("SELECT {COLUMNS} FROM script_runs WHERE id = ?1"),
            [id],
            row_to_record,
        )
        .optional()
        .map_err(|e| AppError::DbError {
            message: e.to_string(),
        })
    }

    /// 还有历史记录的运行 id：输出快照的清理靠它判断哪些目录还活着。
    pub fn run_ids(conn: &Connection) -> Result<Vec<String>, AppError> {
        let mut stmt = conn
            .prepare("SELECT DISTINCT run_id FROM script_runs WHERE run_id IS NOT NULL")
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        rows.map(|row| {
            row.map_err(|e| AppError::DbError {
                message: e.to_string(),
            })
        })
        .collect()
    }

    /// 删除单条（不存在视为已删除），返回它的运行 id，调用方据此删输出快照。
    pub fn delete(conn: &Connection, id: i64) -> Result<Option<String>, AppError> {
        let run_id = Self::get(conn, id)?.and_then(|record| record.run_id);
        conn.execute("DELETE FROM script_runs WHERE id = ?1", [id])
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        Ok(run_id)
    }

    /// 删掉某脚本的全部记录，返回它们的运行 id。
    pub fn clear(conn: &Connection, script_id: i64) -> Result<Vec<String>, AppError> {
        let mut stmt = conn
            .prepare("SELECT run_id FROM script_runs WHERE script_id = ?1 AND run_id IS NOT NULL")
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let rows = stmt
            .query_map([script_id], |row| row.get::<_, String>(0))
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        let run_ids = rows
            .map(|row| {
                row.map_err(|e| AppError::DbError {
                    message: e.to_string(),
                })
            })
            .collect::<Result<Vec<String>, AppError>>()?;
        conn.execute("DELETE FROM script_runs WHERE script_id = ?1", [script_id])
            .map_err(|e| AppError::DbError {
                message: e.to_string(),
            })?;
        Ok(run_ids)
    }
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScriptRunRecord> {
    let status: String = row.get(5)?;
    let params_json: String = row.get(9)?;
    Ok(ScriptRunRecord {
        id: row.get(0)?,
        script_id: row.get(1)?,
        run_id: row.get(2)?,
        started_at: row.get(3)?,
        duration_ms: u64::try_from(row.get::<_, i64>(4)?).unwrap_or(0),
        // 库里的状态串由本模块写入；不认识时按失败处理，不让一条坏记录拖垮整个列表
        status: crate::domain::ScriptRunStatus::parse(&status)
            .unwrap_or(crate::domain::ScriptRunStatus::Failed),
        exit_code: row.get(6)?,
        runtime_ref: row.get(7)?,
        command: row.get(8)?,
        params: serde_json::from_str(&params_json).unwrap_or_default(),
        has_output: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ScriptRunStatus;
    use crate::infrastructure::database::migrations::run_migrations;
    use crate::test_support::TempDir;

    fn conn(data_dir: &std::path::Path) -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        run_migrations(&conn, data_dir).expect("run migrations");
        conn
    }

    fn run(status: ScriptRunStatus) -> NewScriptRun {
        NewScriptRun {
            run_id: Some(uuid::Uuid::new_v4().to_string()),
            duration_ms: 1500,
            status,
            exit_code: Some(0),
            runtime_ref: Some("dev".into()),
            command: "python demo.py".into(),
            params: HashMap::from([("limit".to_string(), "10".to_string())]),
        }
    }

    #[test]
    fn insert_list_roundtrip_newest_first() {
        let conn = conn(TempDir::new("runs-repo").path());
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
        assert_eq!(list[1].runtime_ref.as_deref(), Some("dev"));
        assert_eq!(list[1].params["limit"], "10");
        // 运行 id 随记录存取；有没有输出快照由调用方补，仓库层一律先置 false
        assert_eq!(list[1].run_id, first.run_id);
        assert!(first.run_id.is_some());
        assert!(!first.has_output);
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
        let conn = conn(TempDir::new("runs-repo").path());
        for _ in 0..(KEEP_PER_SCRIPT + 5) {
            ScriptRunsRepo::insert(&conn, 7, &run(ScriptRunStatus::Completed)).expect("insert");
        }
        ScriptRunsRepo::insert(&conn, 8, &run(ScriptRunStatus::Completed)).expect("insert other");
        assert_eq!(
            ScriptRunsRepo::list(&conn, 7).expect("list").len(),
            KEEP_PER_SCRIPT
        );
        assert_eq!(ScriptRunsRepo::list(&conn, 8).expect("list").len(), 1);
        // 被裁剪掉的记录不再出现在存活清单里，它们的输出快照随之成为孤儿
        assert_eq!(
            ScriptRunsRepo::run_ids(&conn).expect("run ids").len(),
            KEEP_PER_SCRIPT + 1
        );
    }

    #[test]
    fn delete_and_clear_report_run_ids_for_snapshot_cleanup() {
        let conn = conn(TempDir::new("runs-repo").path());
        let a = ScriptRunsRepo::insert(&conn, 1, &run(ScriptRunStatus::Completed)).expect("insert");
        let b = ScriptRunsRepo::insert(&conn, 1, &run(ScriptRunStatus::Completed)).expect("insert");
        assert_eq!(
            ScriptRunsRepo::delete(&conn, a.id).expect("delete"),
            a.run_id
        );
        assert_eq!(
            ScriptRunsRepo::delete(&conn, 9999).expect("delete missing is idempotent"),
            None
        );
        assert_eq!(ScriptRunsRepo::list(&conn, 1).expect("list").len(), 1);
        // 旧记录没有运行 id：删除照常，只是没有快照可清
        conn.execute("UPDATE script_runs SET run_id = NULL WHERE id = ?1", [b.id])
            .expect("drop run id");
        assert_eq!(
            ScriptRunsRepo::clear(&conn, 1).expect("clear"),
            Vec::<String>::new()
        );
        assert!(ScriptRunsRepo::list(&conn, 1).expect("list").is_empty());
    }
}
