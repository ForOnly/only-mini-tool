//! `runtimes` 表读写。「每种语言至多一个默认」由部分唯一索引兜底。

use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::RuntimeDto;
use crate::errors::AppError;

pub struct RuntimesRepo;

const COLS: &str = "id, name, language_id, program, args_json, is_default, created_at, \
                    last_check_at, last_check_ok, last_check_detail";

fn db(error: rusqlite::Error) -> AppError {
    AppError::DbError {
        message: error.to_string(),
    }
}

fn row_to_dto(row: &rusqlite::Row<'_>) -> rusqlite::Result<RuntimeDto> {
    let args_json: String = row.get(4)?;
    Ok(RuntimeDto {
        id: row.get(0)?,
        name: row.get(1)?,
        language_id: row.get(2)?,
        program: row.get(3)?,
        // 库里的 JSON 由本模块写入；读不出来属于数据损坏，整条报错而不是悄悄当成空参数
        args: serde_json::from_str(&args_json).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?,
        is_default: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        last_check_at: row.get(7)?,
        last_check_ok: row.get::<_, Option<i64>>(8)?.map(|v| v != 0),
        last_check_detail: row.get(9)?,
    })
}

impl RuntimesRepo {
    pub fn list(conn: &Connection) -> Result<Vec<RuntimeDto>, AppError> {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT {COLS} FROM runtimes ORDER BY name COLLATE NOCASE, id"
            ))
            .map_err(db)?;
        let rows = stmt.query_map([], row_to_dto).map_err(db)?;
        rows.map(|row| row.map_err(db)).collect()
    }

    pub fn get(conn: &Connection, id: i64) -> Result<Option<RuntimeDto>, AppError> {
        conn.query_row(
            &format!("SELECT {COLS} FROM runtimes WHERE id = ?1"),
            [id],
            row_to_dto,
        )
        .optional()
        .map_err(db)
    }

    /// 新增一个非默认运行时，返回新行的 id。只写不读：迁移的数据转换走到这里时，
    /// 后续版本才加的列还不存在。
    pub fn insert(
        conn: &Connection,
        name: &str,
        language_id: &str,
        program: &str,
        args: &[String],
    ) -> Result<i64, AppError> {
        conn.execute(
            "INSERT INTO runtimes (name, language_id, program, args_json) VALUES (?1, ?2, ?3, ?4)",
            params![
                name,
                language_id,
                program,
                serde_json::to_string(args).unwrap_or_else(|_| "[]".into())
            ],
        )
        .map_err(map_write_error)?;
        Ok(conn.last_insert_rowid())
    }

    /// 改名称、程序与前缀参数。程序或参数变了，上次的检查结果不再作数（同一语句里比较的是改之前的值）。
    pub fn update(
        conn: &Connection,
        id: i64,
        name: &str,
        program: &str,
        args: &[String],
    ) -> Result<(), AppError> {
        let args_json = serde_json::to_string(args).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "UPDATE runtimes SET name = ?2, program = ?3, args_json = ?4,
                last_check_at = IIF(program = ?3 AND args_json = ?4, last_check_at, NULL),
                last_check_ok = IIF(program = ?3 AND args_json = ?4, last_check_ok, NULL),
                last_check_detail = IIF(program = ?3 AND args_json = ?4, last_check_detail, NULL)
             WHERE id = ?1",
            params![id, name, program, args_json],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    /// 记下最近一次检查的结果与时间。`detail` 为 None 时保留原有说明
    /// （真实运行成功只知道可用，不知道版本）。
    pub fn record_check(
        conn: &Connection,
        id: i64,
        ok: bool,
        detail: Option<&str>,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE runtimes SET last_check_at = datetime('now'), last_check_ok = ?2,
                last_check_detail = IIF(?3 IS NULL, last_check_detail, ?3)
             WHERE id = ?1",
            params![id, ok as i64, detail],
        )
        .map_err(db)?;
        Ok(())
    }

    /// 名字已被占用时加序号。
    pub fn unique_name(conn: &Connection, wanted: &str) -> Result<String, AppError> {
        let mut name = wanted.to_string();
        let mut seq = 1;
        while conn
            .query_row(
                "SELECT 1 FROM runtimes WHERE name = ?1",
                [&name],
                |_| Ok(()),
            )
            .optional()
            .map_err(db)?
            .is_some()
        {
            name = format!("{wanted} ({seq})");
            seq += 1;
        }
        Ok(name)
    }

    pub fn default_for(
        conn: &Connection,
        language_id: &str,
    ) -> Result<Option<RuntimeDto>, AppError> {
        conn.query_row(
            &format!("SELECT {COLS} FROM runtimes WHERE language_id = ?1 AND is_default = 1"),
            [language_id],
            row_to_dto,
        )
        .optional()
        .map_err(db)
    }

    /// 把某语言的默认运行时换成 `id`；None = 这个语言不设默认。先清后设，不碰唯一索引。
    pub fn set_default(
        conn: &Connection,
        language_id: &str,
        id: Option<i64>,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE runtimes SET is_default = 0 WHERE language_id = ?1 AND is_default = 1",
            [language_id],
        )
        .map_err(db)?;
        if let Some(id) = id {
            conn.execute("UPDATE runtimes SET is_default = 1 WHERE id = ?1", [id])
                .map_err(db)?;
        }
        Ok(())
    }

    pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
        conn.execute("DELETE FROM runtimes WHERE id = ?1", [id])
            .map_err(db)?;
        Ok(())
    }

    /// 绑定了指定运行时的脚本名（删除运行时前的引用检查）。
    pub fn bound_script_names(conn: &Connection, runtime_id: i64) -> Result<Vec<String>, AppError> {
        let mut stmt = conn
            .prepare("SELECT name FROM scripts WHERE runtime_id = ?1 ORDER BY name")
            .map_err(db)?;
        let rows = stmt
            .query_map([runtime_id], |row| row.get::<_, String>(0))
            .map_err(db)?;
        rows.map(|row| row.map_err(db)).collect()
    }

    /// 某种语言下的运行时名称（删除语言前的引用检查）。
    pub fn names_by_language(
        conn: &Connection,
        language_id: &str,
    ) -> Result<Vec<String>, AppError> {
        let mut stmt = conn
            .prepare("SELECT name FROM runtimes WHERE language_id = ?1 ORDER BY name")
            .map_err(db)?;
        let rows = stmt
            .query_map([language_id], |row| row.get::<_, String>(0))
            .map_err(db)?;
        rows.map(|row| row.map_err(db)).collect()
    }
}

/// 名称撞 UNIQUE 约束（SQLITE_CONSTRAINT_UNIQUE = 2067）转成带码错误；
/// 按 extended_code 判断，不依赖 sqlite 版本的措辞。
fn map_write_error(err: rusqlite::Error) -> AppError {
    match err {
        rusqlite::Error::SqliteFailure(ref e, _) if e.extended_code == 2067 => {
            AppError::coded("scripts.runtime_name_exists", "")
        }
        other => db(other),
    }
}
