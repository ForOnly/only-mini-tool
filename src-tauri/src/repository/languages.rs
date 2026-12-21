//! `languages` 表读写。枚举列存 serde 名，env 列存 JSON。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

use crate::domain::LanguageDef;
use crate::errors::AppError;

pub struct LanguagesRepo;

const COLS: &str = "id, label, built_in, extension, line_endings, bom, prelude, launch, \
                    default_program, default_args, env_json, params_module, formatter, \
                    probe, editor_language";

fn db(error: rusqlite::Error) -> AppError {
    AppError::DbError {
        message: error.to_string(),
    }
}

/// 枚举的 serde 名（camelCase 字符串）。
fn to_text<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn from_text<T: DeserializeOwned>(raw: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(raw)).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn from_json<T: DeserializeOwned>(raw: String) -> rusqlite::Result<T> {
    serde_json::from_str(&raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn row_to_def(row: &rusqlite::Row<'_>) -> rusqlite::Result<LanguageDef> {
    Ok(LanguageDef {
        id: row.get(0)?,
        label: row.get(1)?,
        built_in: row.get::<_, i64>(2)? != 0,
        extension: row.get(3)?,
        line_endings: from_text(row.get(4)?)?,
        bom: row.get::<_, i64>(5)? != 0,
        prelude: row.get(6)?,
        launch: from_text(row.get(7)?)?,
        default_program: row.get(8)?,
        default_args: row.get(9)?,
        env: from_json(row.get(10)?)?,
        params_module: from_text(row.get(11)?)?,
        formatter: from_text(row.get(12)?)?,
        probe: row.get(13)?,
        editor_language: row.get(14)?,
    })
}

impl LanguagesRepo {
    /// 内置的排前面，其余按创建顺序。
    pub fn list(conn: &Connection) -> Result<Vec<LanguageDef>, AppError> {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT {COLS} FROM languages ORDER BY built_in DESC, rowid"
            ))
            .map_err(db)?;
        let rows = stmt.query_map([], row_to_def).map_err(db)?;
        rows.map(|row| row.map_err(db)).collect()
    }

    pub fn get(conn: &Connection, id: &str) -> Result<Option<LanguageDef>, AppError> {
        conn.query_row(
            &format!("SELECT {COLS} FROM languages WHERE id = ?1"),
            [id],
            row_to_def,
        )
        .optional()
        .map_err(db)
    }

    pub fn insert(conn: &Connection, def: &LanguageDef) -> Result<(), AppError> {
        conn.execute(
            "INSERT INTO languages (id, label, built_in, extension, line_endings, bom, prelude,
                                    launch, default_program, default_args, env_json,
                                    params_module, formatter, probe, editor_language)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                def.id,
                def.label,
                def.built_in as i64,
                def.extension,
                to_text(&def.line_endings),
                def.bom as i64,
                def.prelude,
                to_text(&def.launch),
                def.default_program,
                def.default_args,
                serde_json::to_string(&def.env).unwrap_or_else(|_| "{}".into()),
                to_text(&def.params_module),
                to_text(&def.formatter),
                def.probe,
                def.editor_language,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    /// `built_in` 不随载荷改动。
    pub fn update(conn: &Connection, def: &LanguageDef) -> Result<(), AppError> {
        conn.execute(
            "UPDATE languages SET
                label = ?2, extension = ?3, line_endings = ?4, bom = ?5, prelude = ?6,
                launch = ?7, default_program = ?8, default_args = ?9, env_json = ?10,
                params_module = ?11, formatter = ?12, probe = ?13, editor_language = ?14
             WHERE id = ?1",
            params![
                def.id,
                def.label,
                def.extension,
                to_text(&def.line_endings),
                def.bom as i64,
                def.prelude,
                to_text(&def.launch),
                def.default_program,
                def.default_args,
                serde_json::to_string(&def.env).unwrap_or_else(|_| "{}".into()),
                to_text(&def.params_module),
                to_text(&def.formatter),
                def.probe,
                def.editor_language,
            ],
        )
        .map_err(db)?;
        Ok(())
    }

    pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
        conn.execute("DELETE FROM languages WHERE id = ?1", [id])
            .map_err(db)?;
        Ok(())
    }
}

/// 名称撞 UNIQUE 约束（SQLITE_CONSTRAINT_UNIQUE = 2067）转成带码错误；按 extended_code
/// 判断而不是匹配文案，后者依赖 sqlite 版本措辞。
fn map_write_error(err: rusqlite::Error) -> AppError {
    match err {
        rusqlite::Error::SqliteFailure(ref e, _) if e.extended_code == 2067 => {
            AppError::coded("scripts.language_id_exists", "")
        }
        other => db(other),
    }
}
