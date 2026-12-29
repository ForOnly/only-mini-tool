use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use tauri::AppHandle;
use tokio::sync::{Mutex, Notify};
use tokio::time::timeout;

use crate::domain::{
    engine_setting_key, parse_inspector_placement, OcrEngineFieldInfo, OcrEngineInfo,
    OcrEngineSettingsSave, OcrEngineTestResult, OcrHistorySource, OcrOutcome, OcrResult,
    OcrSettingsBundle, OcrSettingsSave, DEFAULT_OCR_ACTIVE_ENGINE, DEFAULT_OCR_INSPECTOR_PLACEMENT,
    DEFAULT_OCR_TIMEOUT_MS, MAX_OCR_HISTORY_DAYS, MAX_OCR_HISTORY_LIMIT, OCR_ENGINE_KEY_PREFIX,
    SETTING_OCR_ACTIVE_ENGINE, SETTING_OCR_HISTORY_DAYS, SETTING_OCR_HISTORY_ENABLED,
    SETTING_OCR_HISTORY_LIMIT, SETTING_OCR_INSPECTOR_PLACEMENT, SETTING_OCR_SCREENSHOT_COPY,
    SETTING_OCR_TIMEOUT_MS,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::repository::settings::SettingsRepo;
use crate::services::settings_service::SettingsService;

use super::engines::baidu;
use super::history::OcrHistoryService;
use super::registry::OcrRegistry;
use super::temp;

/// 「测试连接」用的样图：白底黑字，中英文与数字各一行。
const SAMPLE_IMAGE: &[u8] = include_bytes!("../../../assets/ocr-sample.png");

/// 识别单飞 + 可取消。
struct RecognizeGate {
    lock: Mutex<()>,
    cancelled: AtomicBool,
    notify: Notify,
}

fn recognize_gate() -> &'static RecognizeGate {
    static GATE: OnceLock<RecognizeGate> = OnceLock::new();
    GATE.get_or_init(|| RecognizeGate {
        lock: Mutex::new(()),
        cancelled: AtomicBool::new(false),
        notify: Notify::new(),
    })
}

/// 跑一次引擎调用：超时与取消谁先到算谁。
async fn run_engine(
    gate: &RecognizeGate,
    timeout_ms: u64,
    engine_call: impl Future<Output = Result<OcrResult, AppError>>,
) -> Result<OcrResult, AppError> {
    let timed = timeout(Duration::from_millis(timeout_ms), engine_call);
    tokio::select! {
        _ = async {
            loop {
                if gate.cancelled.load(Ordering::SeqCst) {
                    break;
                }
                gate.notify.notified().await;
            }
        } => {
            Err(AppError::OcrCancelled {
                message: "OCR recognition cancelled".into(),
            })
        }
        result = timed => {
            match result {
                Ok(inner) => inner,
                Err(_) => Err(AppError::OcrTimeout {
                    message: format!("OCR timed out after {timeout_ms}ms"),
                }),
            }
        }
    }
}

pub struct OcrService;

impl OcrService {
    fn active_engine_id(db: &Database) -> Result<String, AppError> {
        let raw = SettingsService::get(db, SETTING_OCR_ACTIVE_ENGINE)?
            .unwrap_or_else(|| DEFAULT_OCR_ACTIVE_ENGINE.to_string());
        let id = raw.trim();
        if id.is_empty() {
            return Ok(DEFAULT_OCR_ACTIVE_ENGINE.to_string());
        }
        if !OcrRegistry::global().is_known(id) {
            return Err(AppError::ValidationError {
                message: format!("unknown ocr.active_engine: {id}"),
            });
        }
        Ok(id.to_string())
    }

    /// 取消进行中的识别（无任务时为 no-op）。
    pub fn cancel_recognize() {
        let gate = recognize_gate();
        gate.cancelled.store(true, Ordering::SeqCst);
        gate.notify.notify_waiters();
    }

    /// `engine`：识别页临时切换时指定的引擎，只对本次请求生效；None 或空 = 配置里的默认引擎。
    /// 识别成功后按历史库的设置入库；入库出错不影响结果。
    pub async fn recognize(
        app: &AppHandle,
        db: &Database,
        path: &str,
        engine: Option<&str>,
        source: OcrHistorySource,
    ) -> Result<OcrOutcome, AppError> {
        let gate = recognize_gate();
        let _guard = match gate.lock.try_lock() {
            Ok(guard) => guard,
            Err(_) => {
                return Err(AppError::OcrBusy {
                    message: "OCR recognition already in progress".into(),
                });
            }
        };

        gate.cancelled.store(false, Ordering::SeqCst);

        // 指定了未注册的引擎直接报错，不静默回落到默认引擎
        let active_id = match engine.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) if OcrRegistry::global().is_known(id) => id.to_string(),
            Some(id) => {
                return Err(AppError::ValidationError {
                    message: format!("unknown ocr engine: {id}"),
                })
            }
            None => Self::active_engine_id(db)?,
        };
        let registry = OcrRegistry::global();
        let cfg = registry.load_config(db, &active_id)?;
        registry.require_configured(&active_id, &cfg)?;

        let timeout_ms = SettingsService::ocr_timeout_ms(db)?;
        let bytes = temp::read_image_bytes(path)?;
        if bytes.is_empty() {
            return Err(AppError::OcrBadImage {
                message: "image file is empty".into(),
            });
        }

        let started = Instant::now();
        let result = run_engine(
            gate,
            timeout_ms,
            registry.engine(&active_id)?.recognize(&bytes, &cfg),
        )
        .await?;
        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let history_id =
            OcrHistoryService::record(app, db, source, &result.engine, path, &result, duration_ms);
        Ok(OcrOutcome { result, history_id })
    }

    /// 字段值必须属于这个引擎：键在 `ocr.engine.<id>.` 下，字段在规格里。
    fn check_field_keys(engine: &str, values: &HashMap<String, String>) -> Result<(), AppError> {
        let spec = OcrRegistry::global().engine(engine)?.spec();
        let prefix = format!("{OCR_ENGINE_KEY_PREFIX}{engine}.");
        for key in values.keys() {
            let Some(field) = key.strip_prefix(&prefix) else {
                return Err(AppError::ValidationError {
                    message: format!("unexpected settings key for engine {engine}: {key}"),
                });
            };
            if !spec.fields.iter().any(|f| f.name == field) {
                return Err(AppError::ValidationError {
                    message: format!("unknown field for engine {engine}: {field}"),
                });
            }
        }
        Ok(())
    }

    pub fn get_settings(db: &Database) -> Result<OcrSettingsBundle, AppError> {
        let registry = OcrRegistry::global();
        let active_engine = SettingsService::get(db, SETTING_OCR_ACTIVE_ENGINE)?
            .unwrap_or_else(|| DEFAULT_OCR_ACTIVE_ENGINE.to_string());
        let active_engine = {
            let trimmed = active_engine.trim();
            if registry.is_known(trimmed) {
                trimmed.to_string()
            } else {
                DEFAULT_OCR_ACTIVE_ENGINE.to_string()
            }
        };

        let timeout_ms = SettingsService::get(db, SETTING_OCR_TIMEOUT_MS)?
            .unwrap_or_else(|| DEFAULT_OCR_TIMEOUT_MS.to_string());

        let inspector_placement = SettingsService::get(db, SETTING_OCR_INSPECTOR_PLACEMENT)?
            .unwrap_or_else(|| DEFAULT_OCR_INSPECTOR_PLACEMENT.to_string());
        let inspector_placement = parse_inspector_placement(&inspector_placement)
            .unwrap_or(DEFAULT_OCR_INSPECTOR_PLACEMENT)
            .to_string();

        let history_enabled = OcrHistoryService::history_enabled(db)?;
        let history_limit = SettingsService::ocr_history_limit(db)?;
        let history_days = SettingsService::ocr_history_days(db)?;
        let screenshot_copy =
            SettingsService::get(db, SETTING_OCR_SCREENSHOT_COPY)?.as_deref() == Some("true");

        let mut engines = Vec::new();
        let mut values = HashMap::new();
        values.insert(SETTING_OCR_ACTIVE_ENGINE.to_string(), active_engine.clone());
        values.insert(SETTING_OCR_TIMEOUT_MS.to_string(), timeout_ms.clone());
        values.insert(
            SETTING_OCR_INSPECTOR_PLACEMENT.to_string(),
            inspector_placement.clone(),
        );

        for spec in registry.specs() {
            let mut fields = Vec::new();
            for field in spec.fields {
                let setting_key = engine_setting_key(spec.id, field.name);
                let val = SettingsService::get(db, &setting_key)?.unwrap_or_default();
                values.insert(setting_key.clone(), val);
                fields.push(OcrEngineFieldInfo {
                    name: field.name.to_string(),
                    setting_key,
                    required: field.required,
                    kind: field.kind,
                    help_url: field.help_url.map(str::to_string),
                });
            }
            engines.push(OcrEngineInfo {
                id: spec.id.to_string(),
                fields,
            });
        }

        Ok(OcrSettingsBundle {
            active_engine,
            timeout_ms,
            inspector_placement,
            history_enabled,
            history_limit,
            history_days,
            screenshot_copy,
            engines,
            values,
        })
    }

    /// 与引擎无关的全局设置。引擎字段走 `save_engine_settings`，默认引擎不跟着变。
    pub fn save_settings(db: &Database, payload: OcrSettingsSave) -> Result<(), AppError> {
        let registry = OcrRegistry::global();
        let active = payload.active_engine.trim();
        if !registry.is_known(active) {
            return Err(AppError::ValidationError {
                message: format!("invalid ocr.active_engine: {active}"),
            });
        }

        let timeout = payload.timeout_ms.trim();
        let ms: u64 = timeout.parse().map_err(|_| AppError::ValidationError {
            message: format!("invalid ocr.timeout_ms: {timeout}"),
        })?;
        if ms == 0 {
            return Err(AppError::ValidationError {
                message: "ocr.timeout_ms must be > 0".into(),
            });
        }

        let placement =
            parse_inspector_placement(&payload.inspector_placement).ok_or_else(|| {
                AppError::ValidationError {
                    message: format!(
                        "invalid ocr.inspector_placement: {}",
                        payload.inspector_placement
                    ),
                }
            })?;

        for (what, value, max) in [
            (
                "ocr.history_limit",
                payload.history_limit,
                MAX_OCR_HISTORY_LIMIT,
            ),
            (
                "ocr.history_days",
                payload.history_days,
                MAX_OCR_HISTORY_DAYS,
            ),
        ] {
            if value > max {
                return Err(AppError::ValidationError {
                    message: format!("{what} must be <= {max}"),
                });
            }
        }

        SettingsService::set(db, SETTING_OCR_ACTIVE_ENGINE, active)?;
        SettingsService::set(db, SETTING_OCR_TIMEOUT_MS, &ms.to_string())?;
        SettingsService::set(db, SETTING_OCR_INSPECTOR_PLACEMENT, placement)?;
        SettingsService::set(
            db,
            SETTING_OCR_HISTORY_ENABLED,
            if payload.history_enabled {
                "true"
            } else {
                "false"
            },
        )?;
        SettingsService::set(
            db,
            SETTING_OCR_HISTORY_LIMIT,
            &payload.history_limit.to_string(),
        )?;
        SettingsService::set(
            db,
            SETTING_OCR_HISTORY_DAYS,
            &payload.history_days.to_string(),
        )?;
        SettingsService::set(
            db,
            SETTING_OCR_SCREENSHOT_COPY,
            if payload.screenshot_copy {
                "true"
            } else {
                "false"
            },
        )?;
        Ok(())
    }

    /// 保存一个引擎的字段。规格里的每个字段都以表单为准，没给的就是清空。
    pub fn save_engine_settings(
        db: &Database,
        payload: OcrEngineSettingsSave,
    ) -> Result<(), AppError> {
        let engine_id = payload.engine.trim();
        if !OcrRegistry::global().is_known(engine_id) {
            return Err(AppError::ValidationError {
                message: format!("invalid ocr engine: {engine_id}"),
            });
        }
        Self::check_field_keys(engine_id, &payload.values)?;

        let spec = OcrRegistry::global().engine(engine_id)?.spec();
        // 全部字段一个事务写完：中途失败不会留下半新半旧的配置
        db.with_tx(|conn| {
            for field in spec.fields {
                let key = engine_setting_key(engine_id, field.name);
                let val = payload
                    .values
                    .get(&key)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                SettingsRepo::set(conn, &key, &val)?;
            }
            Ok(())
        })?;

        // 百度密钥变更后丢弃进程内 token 缓存
        if engine_id == "baidu" {
            baidu::invalidate_token_cache();
        }
        Ok(())
    }

    /// 用表单里的当前值拿内置样图真识别一次。密码字段留空时沿用已保存的，不必为了测试先填一遍。
    pub async fn test_engine(
        db: &Database,
        payload: OcrEngineSettingsSave,
    ) -> Result<OcrEngineTestResult, AppError> {
        let engine_id = payload.engine.trim();
        if !OcrRegistry::global().is_known(engine_id) {
            return Err(AppError::ValidationError {
                message: format!("invalid ocr engine: {engine_id}"),
            });
        }
        Self::check_field_keys(engine_id, &payload.values)?;

        let gate = recognize_gate();
        let _guard = match gate.lock.try_lock() {
            Ok(guard) => guard,
            Err(_) => {
                return Err(AppError::OcrBusy {
                    message: "OCR recognition already in progress".into(),
                });
            }
        };
        gate.cancelled.store(false, Ordering::SeqCst);

        let registry = OcrRegistry::global();
        let mut cfg = registry.load_config(db, engine_id)?;
        for field in registry.engine(engine_id)?.spec().fields {
            let key = engine_setting_key(engine_id, field.name);
            if let Some(value) = payload
                .values
                .get(&key)
                .map(|s| s.trim())
                .filter(|value| !value.is_empty())
            {
                cfg.values.insert(field.name.to_string(), value.to_string());
            }
        }
        registry.require_configured(engine_id, &cfg)?;

        let timeout_ms = SettingsService::ocr_timeout_ms(db)?;
        let started = Instant::now();
        let result = run_engine(
            gate,
            timeout_ms,
            registry.engine(engine_id)?.recognize(SAMPLE_IMAGE, &cfg),
        )
        .await?;
        Ok(OcrEngineTestResult {
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            word_count: result.words.len(),
            text: result.text,
        })
    }

    pub fn stage_image_file(app: &AppHandle, source: &str) -> Result<String, AppError> {
        temp::stage_image_file(app, source)
    }

    pub fn stage_image_bytes(
        app: &AppHandle,
        bytes: Vec<u8>,
        ext: String,
    ) -> Result<String, AppError> {
        temp::stage_image_bytes(app, &bytes, &ext)
    }

    pub fn save_clipboard_image(app: &AppHandle) -> Result<String, AppError> {
        temp::save_clipboard_image(app)
    }

    pub fn rotate_image_orientation(
        app: &AppHandle,
        path: &str,
        degrees: i32,
    ) -> Result<String, AppError> {
        temp::rotate_image_orientation(app, path, degrees)
    }

    pub fn clear_ocr_temp(app: &AppHandle) -> Result<(), AppError> {
        temp::clear_ocr_temp(app)
    }

    pub fn list_image_files(dir: &str) -> Result<Vec<String>, AppError> {
        temp::list_image_files(dir)
    }

    /// 进入截图框选：定格各显示器此刻的画面，返回显示器的块数。阻塞调用，放在阻塞线程上。
    pub fn begin_screenshot() -> Result<usize, AppError> {
        super::screenshot::begin()
    }

    /// 从定格的画面里裁出选区，写成临时目录里的 PNG。阻塞调用，放在阻塞线程上。
    pub fn capture_screen_region(
        app: &AppHandle,
        region: crate::domain::ScreenRegion,
    ) -> Result<String, AppError> {
        super::screenshot::stage_region(app, region)
    }

    pub fn end_screenshot() {
        super::screenshot::end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{init_secret_store, TempDir};

    fn db() -> (TempDir, Database) {
        let dir = TempDir::new("ocr-service");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        init_secret_store();
        SettingsService::ensure_defaults(&db).expect("defaults");
        (dir, db)
    }

    fn code_of<T: std::fmt::Debug>(result: Result<T, AppError>) -> &'static str {
        match result.expect_err("must be rejected") {
            AppError::ValidationError { .. } => "validation_error",
            other => panic!("unexpected error: {other:?}"),
        }
    }

    /// 这些用例只走到校验，不落任何字段。
    #[test]
    fn engine_settings_only_accept_keys_of_that_engine() {
        let (_dir, db) = db();
        for (engine, values) in [
            (
                "baidu",
                HashMap::from([(
                    "ocr.engine.paddle.access_token".to_string(),
                    "x".to_string(),
                )]),
            ),
            (
                "baidu",
                HashMap::from([("ocr.engine.baidu.nope".to_string(), "x".to_string())]),
            ),
            ("unknown", HashMap::new()),
        ] {
            assert_eq!(
                code_of(OcrService::save_engine_settings(
                    &db,
                    OcrEngineSettingsSave {
                        engine: engine.into(),
                        values,
                    }
                )),
                "validation_error",
                "{engine}"
            );
        }
    }

    #[test]
    fn global_settings_roundtrip_and_reject_out_of_range_history_limits() {
        let (_dir, db) = db();
        let payload = |limit: u32, days: u32| OcrSettingsSave {
            active_engine: "paddle".into(),
            timeout_ms: "1500".into(),
            inspector_placement: "bottom".into(),
            history_enabled: false,
            history_limit: limit,
            history_days: days,
            screenshot_copy: false,
        };
        assert_eq!(
            code_of(OcrService::save_settings(
                &db,
                payload(MAX_OCR_HISTORY_LIMIT + 1, 30)
            )),
            "validation_error"
        );
        assert_eq!(
            code_of(OcrService::save_settings(
                &db,
                payload(200, MAX_OCR_HISTORY_DAYS + 1)
            )),
            "validation_error"
        );

        // 默认值：开着、200 条、30 天、截图后自动复制
        let bundle = OcrService::get_settings(&db).expect("bundle");
        assert!(bundle.history_enabled && bundle.screenshot_copy);
        assert_eq!((bundle.history_limit, bundle.history_days), (200, 30));

        OcrService::save_settings(&db, payload(0, 0)).expect("save");
        let bundle = OcrService::get_settings(&db).expect("bundle");
        assert_eq!(bundle.active_engine, "paddle");
        assert_eq!(bundle.timeout_ms, "1500");
        assert_eq!(bundle.inspector_placement, "bottom");
        assert!(!bundle.history_enabled && !bundle.screenshot_copy);
        assert_eq!((bundle.history_limit, bundle.history_days), (0, 0));
    }
}
