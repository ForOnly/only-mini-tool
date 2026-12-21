//! 识别历史：识别完成的记录。行不可变，只增、删、查。

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::{OcrHistoryEntry, OcrHistorySource, OcrWord};
use crate::errors::AppError;

/// 新增一条历史记录所需的内容。
pub struct NewOcrHistory<'a> {
    pub source: OcrHistorySource,
    pub engine: &'a str,
    /// 历史目录里的文件名
    pub image_file: &'a str,
    pub width: u32,
    pub height: u32,
    pub text: &'a str,
    pub words_json: &'a str,
    pub duration_ms: u64,
}

const COLUMNS: &str =
    "id, created_at, source, engine, image_file, width, height, text, words_json, duration_ms";

fn db(error: rusqlite::Error) -> AppError {
    AppError::DbError {
        message: error.to_string(),
    }
}

fn row_to_entry(row: &rusqlite::Row<'_>, history_dir: &Path) -> rusqlite::Result<OcrHistoryEntry> {
    let source: String = row.get(2)?;
    let source = OcrHistorySource::parse(&source).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, {
            format!("unknown ocr_history.source: {source}").into()
        })
    })?;
    let image_file: String = row.get(4)?;
    let words_json: String = row.get(8)?;
    let words: Vec<OcrWord> = serde_json::from_str(&words_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, {
            format!("bad ocr_history.words_json: {error}").into()
        })
    })?;
    Ok(OcrHistoryEntry {
        id: row.get(0)?,
        created_at: row.get(1)?,
        source,
        engine: row.get(3)?,
        image_path: history_dir.join(&image_file).to_string_lossy().into_owned(),
        width: row.get(5)?,
        height: row.get(6)?,
        text: row.get(7)?,
        words,
        duration_ms: row.get(9)?,
    })
}

/// LIKE 的通配符按字面匹配：`\` `%` `_` 前面补上转义符。
fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub struct OcrHistoryRepo;

impl OcrHistoryRepo {
    pub fn insert(conn: &Connection, row: &NewOcrHistory<'_>) -> Result<i64, AppError> {
        conn.execute(
            "INSERT INTO ocr_history
                 (source, engine, image_file, width, height, text, words_json, duration_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                row.source.as_str(),
                row.engine,
                row.image_file,
                row.width,
                row.height,
                row.text,
                row.words_json,
                i64::try_from(row.duration_ms).unwrap_or(i64::MAX),
            ],
        )
        .map_err(db)?;
        Ok(conn.last_insert_rowid())
    }

    /// 新的在前。`search` 非空时只留全文里含有它的记录。
    pub fn list(
        conn: &Connection,
        history_dir: &Path,
        search: Option<&str>,
        limit: u32,
    ) -> Result<Vec<OcrHistoryEntry>, AppError> {
        let search = search.map(str::trim).filter(|text| !text.is_empty());
        let filter = if search.is_some() {
            "WHERE text LIKE '%' || ?2 || '%' ESCAPE '\\'"
        } else {
            ""
        };
        let mut stmt = conn
            .prepare(&format!(
                "SELECT {COLUMNS} FROM ocr_history {filter} ORDER BY id DESC LIMIT ?1"
            ))
            .map_err(db)?;
        let to_entry = |row: &rusqlite::Row<'_>| row_to_entry(row, history_dir);
        let entries: Result<Vec<OcrHistoryEntry>, rusqlite::Error> = match search {
            Some(text) => stmt
                .query_map(params![limit, escape_like(text)], to_entry)
                .map_err(db)?
                .collect(),
            None => stmt
                .query_map(params![limit], to_entry)
                .map_err(db)?
                .collect(),
        };
        entries.map_err(db)
    }

    pub fn get(
        conn: &Connection,
        history_dir: &Path,
        id: i64,
    ) -> Result<Option<OcrHistoryEntry>, AppError> {
        conn.query_row(
            &format!("SELECT {COLUMNS} FROM ocr_history WHERE id = ?1"),
            params![id],
            |row| row_to_entry(row, history_dir),
        )
        .optional()
        .map_err(db)
    }

    /// 删一行，返回它的图片文件名，调用方据此删文件。
    pub fn delete(conn: &Connection, id: i64) -> Result<Option<String>, AppError> {
        conn.query_row(
            "DELETE FROM ocr_history WHERE id = ?1 RETURNING image_file",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(db)
    }

    /// 清空，返回被删的图片文件名。
    pub fn clear(conn: &Connection) -> Result<Vec<String>, AppError> {
        let mut stmt = conn
            .prepare("DELETE FROM ocr_history RETURNING image_file")
            .map_err(db)?;
        let names = stmt
            .query_map([], |row| row.get(0))
            .map_err(db)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(db)?;
        Ok(names)
    }

    /// 删掉超出保留策略的行，返回被删的图片文件名。`limit` / `days` 为 0 表示那一项不限。
    pub fn prune(conn: &Connection, limit: u32, days: u32) -> Result<Vec<String>, AppError> {
        let mut stmt = conn
            .prepare(
                "DELETE FROM ocr_history
                 WHERE (?1 > 0 AND created_at < datetime('now', '-' || ?1 || ' days'))
                    OR (?2 > 0 AND id NOT IN (
                        SELECT id FROM ocr_history ORDER BY id DESC LIMIT ?2))
                 RETURNING image_file",
            )
            .map_err(db)?;
        let names = stmt
            .query_map(params![i64::from(days), i64::from(limit)], |row| row.get(0))
            .map_err(db)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(db)?;
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;
    use crate::infrastructure::database::migrations;
    use crate::test_support::TempDir;

    fn word(text: &str) -> OcrWord {
        OcrWord {
            text: text.into(),
            rect: crate::domain::OcrRect {
                left: 0,
                top: 0,
                width: 1,
                height: 1,
            },
            confidence: None,
            line: None,
        }
    }

    fn insert(conn: &Connection, id: i64, text: &str) -> i64 {
        conn.execute(
            "INSERT INTO ocr_history (id, source, engine, image_file, width, height, text, words_json)
             VALUES (?1, 'file', 'baidu', ?2, 10, 20, ?3, ?4)",
            params![id, format!("{id}.png"), text, serde_json::to_string(&[word(text)]).unwrap()],
        )
        .expect("insert");
        id
    }

    fn setup() -> (TempDir, Connection) {
        let dir = TempDir::new("ocr-history-repo");
        let conn = Connection::open_in_memory().expect("open in-memory db");
        migrations::run_migrations(&conn, dir.path()).expect("migrate");
        (dir, conn)
    }

    #[test]
    fn insert_and_list_newest_first_with_search_matching_text_literally() {
        let (dir, conn) = setup();
        let row_id = OcrHistoryRepo::insert(
            &conn,
            &NewOcrHistory {
                source: OcrHistorySource::Screenshot,
                engine: "paddle",
                image_file: "a.png",
                width: 4,
                height: 3,
                text: "hello 100% world",
                words_json: &serde_json::to_string(&[word("hello")]).unwrap(),
                duration_ms: 42,
            },
        )
        .expect("insert");
        insert(&conn, row_id + 1, "second entry");
        let dir_path = dir.path();
        let path_of = |entry: &OcrHistoryEntry| {
            Path::new(&entry.image_path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };

        let all = OcrHistoryRepo::list(&conn, dir_path, None, 10).expect("list");
        assert_eq!(all.len(), 2);
        // 新的在前，图片路径是历史目录里的绝对路径
        assert_eq!(path_of(&all[0]), "2.png");
        assert_eq!(path_of(&all[1]), "a.png");
        assert_eq!(all[1].source, OcrHistorySource::Screenshot);
        assert_eq!(all[1].words[0].text, "hello");
        assert_eq!(all[1].duration_ms, Some(42));
        // 条数上限
        assert_eq!(
            OcrHistoryRepo::list(&conn, dir_path, None, 1)
                .expect("one")
                .len(),
            1
        );
        // % 和空白搜索词不当通配符、不筛选
        assert_eq!(
            OcrHistoryRepo::list(&conn, dir_path, Some("100%"), 10)
                .expect("search")
                .len(),
            1
        );
        assert_eq!(
            OcrHistoryRepo::list(&conn, dir_path, Some("   "), 10)
                .expect("blank")
                .len(),
            2
        );
        assert!(OcrHistoryRepo::list(&conn, dir_path, Some("zzz"), 10)
            .expect("none")
            .is_empty());
    }

    #[test]
    fn delete_and_clear_report_the_image_files_to_remove() {
        let (_dir, conn) = setup();
        insert(&conn, 1, "one");
        insert(&conn, 2, "two");

        assert_eq!(
            OcrHistoryRepo::delete(&conn, 1).expect("delete").as_deref(),
            Some("1.png")
        );
        assert_eq!(OcrHistoryRepo::delete(&conn, 1).expect("gone"), None);
        assert_eq!(
            OcrHistoryRepo::clear(&conn).expect("clear"),
            vec!["2.png".to_string()]
        );
        assert!(OcrHistoryRepo::clear(&conn).expect("empty").is_empty());
    }

    #[test]
    fn prune_keeps_the_newest_within_count_and_age_limits() {
        let (dir, conn) = setup();
        for id in 1..=5 {
            insert(&conn, id, &format!("entry {id}"));
        }
        // 前两条按天数算早就过期了
        conn.execute(
            "UPDATE ocr_history SET created_at = datetime('now', '-40 days') WHERE id <= 2",
            [],
        )
        .expect("age rows");

        let mut removed = OcrHistoryRepo::prune(&conn, 2, 30).expect("prune");
        removed.sort();
        assert_eq!(removed, vec!["1.png", "2.png", "3.png"]);
        assert_eq!(
            OcrHistoryRepo::list(&conn, dir.path(), None, 10)
                .expect("left")
                .len(),
            2
        );

        // 两项都是 0 = 都不限
        assert!(OcrHistoryRepo::prune(&conn, 0, 0)
            .expect("unlimited")
            .is_empty());
    }
}
