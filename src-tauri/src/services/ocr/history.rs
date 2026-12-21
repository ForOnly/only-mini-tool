//! 识别历史：识别完成后把原图拷进应用数据目录、记一行，再按保留策略清理。
//! 存图或写库出错只记日志——识别已经成功，不能因为记历史把它变成失败。

use std::path::{Path, PathBuf};

use tauri::AppHandle;

use crate::domain::{
    OcrHistoryEntry, OcrHistoryQuery, OcrHistorySource, OcrResult, SETTING_OCR_HISTORY_ENABLED,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::{ensure_dirs, ocr_history_dir};
use crate::repository::ocr_history::{NewOcrHistory, OcrHistoryRepo};
use crate::services::settings_service::SettingsService;

/// 缩略图的最长边
const THUMB_EDGE: u32 = 320;

/// 缩略图的文件名：原图去掉扩展名，加 `-thumb.png`。前端按同一条规则拼路径。
pub const THUMB_SUFFIX: &str = "-thumb.png";

pub struct OcrHistoryService;

impl OcrHistoryService {
    pub(super) fn history_enabled(db: &Database) -> Result<bool, AppError> {
        Ok(SettingsService::get(db, SETTING_OCR_HISTORY_ENABLED)?.as_deref() == Some("true"))
    }

    /// 识别完成后入库，返回行 id。历史库关着时返回 None；出错也返回 None 并记日志。
    pub fn record(
        app: &AppHandle,
        db: &Database,
        source: OcrHistorySource,
        engine: &str,
        image_path: &str,
        result: &OcrResult,
        duration_ms: u64,
    ) -> Option<i64> {
        match Self::try_record(app, db, source, engine, image_path, result, duration_ms) {
            Ok(id) => id,
            Err(error) => {
                tracing::warn!("[ocr] history record failed: {error}");
                None
            }
        }
    }

    fn try_record(
        app: &AppHandle,
        db: &Database,
        source: OcrHistorySource,
        engine: &str,
        image_path: &str,
        result: &OcrResult,
        duration_ms: u64,
    ) -> Result<Option<i64>, AppError> {
        if !Self::history_enabled(db)? {
            return Ok(None);
        }
        ensure_dirs(app)?;
        let dir = ocr_history_dir(app)?;
        let row_id = Self::insert(&dir, db, source, engine, image_path, result, duration_ms)?;
        Self::prune(app, db)?;
        Ok(Some(row_id))
    }

    /// 原图拷进历史目录并记一行；行没写进去时，刚拷的图一并收走。
    fn insert(
        dir: &Path,
        db: &Database,
        source: OcrHistorySource,
        engine: &str,
        image_path: &str,
        result: &OcrResult,
        duration_ms: u64,
    ) -> Result<i64, AppError> {
        let source_path = Path::new(image_path);
        let (width, height) =
            image::image_dimensions(source_path).map_err(|error| AppError::OcrBadImage {
                message: format!("failed to read image size: {error}"),
            })?;
        let stem = uuid::Uuid::new_v4().to_string();
        let ext = source_path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("png");
        let image_file = format!("{stem}.{ext}");
        std::fs::copy(source_path, dir.join(&image_file)).map_err(|error| {
            AppError::InternalError {
                message: format!("failed to copy image into history: {error}"),
            }
        })?;

        let words_json =
            serde_json::to_string(&result.words).map_err(|error| AppError::InternalError {
                message: format!("serialize history words: {error}"),
            })?;
        let row = NewOcrHistory {
            source,
            engine,
            image_file: &image_file,
            width,
            height,
            text: &result.text,
            words_json: &words_json,
            duration_ms,
        };
        let row_id = match db.with_conn(|conn| OcrHistoryRepo::insert(conn, &row)) {
            Ok(id) => id,
            Err(error) => {
                // 行没写进去，刚拷进去的图不留
                let _ = std::fs::remove_file(dir.join(&image_file));
                return Err(error);
            }
        };
        Self::spawn_thumbnail(
            dir.join(&image_file),
            dir.join(format!("{stem}{THUMB_SUFFIX}")),
        );
        Ok(row_id)
    }

    /// 缩略图在后台生成：解码大图要几百毫秒，不该拖住识别结果的返回。
    /// 生成失败不影响历史，列表里直接显示原图。
    fn spawn_thumbnail(source: PathBuf, target: PathBuf) {
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(error) = Self::write_thumbnail(&source, &target) {
                tracing::warn!("[ocr] history thumbnail failed: {error}");
            }
        });
    }

    fn write_thumbnail(source: &Path, target: &Path) -> Result<(), AppError> {
        image::open(source)
            .and_then(|image| {
                image
                    .thumbnail(THUMB_EDGE, THUMB_EDGE)
                    .save_with_format(target, image::ImageFormat::Png)
            })
            .map_err(|error| AppError::InternalError {
                message: format!("failed to write history thumbnail: {error}"),
            })
    }

    fn remove_files(dir: &Path, image_files: &[String]) {
        for image_file in image_files {
            let _ = std::fs::remove_file(dir.join(image_file));
            if let Some(stem) = Path::new(image_file).file_stem() {
                let _ = std::fs::remove_file(
                    dir.join(format!("{}{THUMB_SUFFIX}", stem.to_string_lossy())),
                );
            }
        }
    }

    /// 按保留策略清掉超出的行与图片。历史库关着时不动已有的记录。
    pub fn prune(app: &AppHandle, db: &Database) -> Result<(), AppError> {
        if !Self::history_enabled(db)? {
            return Ok(());
        }
        let (limit, days) = (
            SettingsService::ocr_history_limit(db)?,
            SettingsService::ocr_history_days(db)?,
        );
        let dir = ocr_history_dir(app)?;
        let removed = db.with_conn(|conn| OcrHistoryRepo::prune(conn, limit, days))?;
        Self::remove_files(&dir, &removed);
        Ok(())
    }

    pub fn list(
        app: &AppHandle,
        db: &Database,
        query: OcrHistoryQuery,
    ) -> Result<Vec<OcrHistoryEntry>, AppError> {
        let dir = ocr_history_dir(app)?;
        db.with_conn(|conn| OcrHistoryRepo::list(conn, &dir, query.search.as_deref(), query.limit))
    }

    pub fn get(app: &AppHandle, db: &Database, id: i64) -> Result<OcrHistoryEntry, AppError> {
        let dir = ocr_history_dir(app)?;
        db.with_conn(|conn| OcrHistoryRepo::get(conn, &dir, id))?
            .ok_or_else(|| AppError::coded("ocr.history_not_found", id.to_string()))
    }

    pub fn delete(app: &AppHandle, db: &Database, id: i64) -> Result<(), AppError> {
        let removed = db.with_conn(|conn| OcrHistoryRepo::delete(conn, id))?;
        if let Some(image_file) = removed {
            let dir = ocr_history_dir(app)?;
            Self::remove_files(&dir, &[image_file]);
        }
        Ok(())
    }

    /// 清空历史。目录整个删掉再建，残留的孤儿图片一并带走。
    pub fn clear(app: &AppHandle, db: &Database) -> Result<(), AppError> {
        db.with_conn(OcrHistoryRepo::clear)?;
        let dir = ocr_history_dir(app)?;
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|error| AppError::InternalError {
                message: format!("failed to clear ocr history dir: {error}"),
            })?;
        }
        std::fs::create_dir_all(&dir).map_err(|error| AppError::InternalError {
            message: format!("failed to recreate ocr history dir: {error}"),
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{OcrRect, OcrWord};
    use crate::test_support::TempDir;

    fn word(text: &str) -> OcrWord {
        OcrWord {
            text: text.into(),
            rect: OcrRect {
                left: 0,
                top: 0,
                width: 1,
                height: 1,
            },
            confidence: None,
            line: None,
        }
    }

    fn sample_png(path: &Path, width: u32, height: u32) {
        image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]))
            .save_with_format(path, image::ImageFormat::Png)
            .expect("write sample png");
    }

    /// 库里只带迁移、不种设置：入库这一步不看开关，也就不碰凭据库。
    #[test]
    fn insert_copies_the_image_and_records_size_text_and_words() {
        let dir = TempDir::new("ocr-history-service");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        let sample = dir.path().join("sample.png");
        sample_png(&sample, 8, 6);
        let result = OcrResult {
            engine: "baidu".into(),
            words: vec![word("你好")],
            text: "你好".into(),
        };

        let id = OcrHistoryService::insert(
            dir.path(),
            &db,
            OcrHistorySource::Screenshot,
            "baidu",
            sample.to_str().unwrap(),
            &result,
            12,
        )
        .expect("insert");

        let entry = db
            .with_conn(|conn| OcrHistoryRepo::get(conn, dir.path(), id))
            .expect("get")
            .expect("row");
        assert_eq!(
            (entry.source, entry.engine.as_str()),
            (OcrHistorySource::Screenshot, "baidu")
        );
        assert_eq!((entry.width, entry.height), (8, 6));
        assert_eq!((entry.text.as_str(), entry.words.len()), ("你好", 1));
        assert_eq!(entry.duration_ms, Some(12));
        assert!(Path::new(&entry.image_path).exists());
    }

    #[test]
    fn thumbnail_keeps_the_aspect_ratio_inside_the_longest_edge() {
        let dir = TempDir::new("ocr-history-thumb");
        let source = dir.path().join("big.png");
        sample_png(&source, 1600, 400);
        let target = dir.path().join("big-thumb.png");

        OcrHistoryService::write_thumbnail(&source, &target).expect("thumbnail");

        let (width, height) = image::image_dimensions(&target).expect("read thumbnail");
        assert_eq!((width, height), (THUMB_EDGE, THUMB_EDGE / 4));
    }
}
