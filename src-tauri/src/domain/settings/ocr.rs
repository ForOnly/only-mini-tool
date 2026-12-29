//! OCR 工具全局 settings 键（ocr.*）；引擎字段键由 Registry 按 spec 拼装。

pub const SETTING_OCR_SETTINGS_VERSION: &str = "ocr.settings_version";
pub const SETTING_OCR_ACTIVE_ENGINE: &str = "ocr.active_engine";
pub const SETTING_OCR_TIMEOUT_MS: &str = "ocr.timeout_ms";
pub const SETTING_OCR_INSPECTOR_PLACEMENT: &str = "ocr.inspector_placement";

/// 识别历史库：`"true"` / `"false"`。
pub const SETTING_OCR_HISTORY_ENABLED: &str = "ocr.history_enabled";
/// 历史保留条数上限；0 = 不限条数
pub const SETTING_OCR_HISTORY_LIMIT: &str = "ocr.history_limit";
/// 历史保留天数上限；0 = 不限天数
pub const SETTING_OCR_HISTORY_DAYS: &str = "ocr.history_days";
/// 截图识别后自动把全文复制进剪贴板：`"true"` / `"false"`。
pub const SETTING_OCR_SCREENSHOT_COPY: &str = "ocr.screenshot_copy";

/// 凭据库里的旧密钥已经完整迁过一轮：之后启动直接跳过迁移。前缀是 `ocr.`，
/// schema 重置会把它删掉，重置后的库重新清凭据库、重新迁移。
pub const SETTING_OCR_SECRETS_MIGRATED: &str = "ocr.secrets_migrated";
/// 这一版 schema 的凭据库清理已经成功过；没写就是还没清成，下次启动重试。
pub const SETTING_OCR_SECRETS_WIPED: &str = "ocr.secrets_wiped";

/// 引擎字段键前缀：`ocr.engine.<id>.<field>`。
pub const OCR_ENGINE_KEY_PREFIX: &str = "ocr.engine.";

pub const OCR_SETTINGS_VERSION: u32 = 2;
pub const DEFAULT_OCR_TIMEOUT_MS: u64 = 60_000;
pub const DEFAULT_OCR_ACTIVE_ENGINE: &str = "baidu";
pub const DEFAULT_OCR_INSPECTOR_PLACEMENT: &str = "right";
pub const DEFAULT_OCR_HISTORY_LIMIT: u32 = 200;
pub const DEFAULT_OCR_HISTORY_DAYS: u32 = 30;
pub const MAX_OCR_HISTORY_LIMIT: u32 = 10_000;
pub const MAX_OCR_HISTORY_DAYS: u32 = 3650;

pub fn engine_setting_key(engine_id: &str, field: &str) -> String {
    format!("{OCR_ENGINE_KEY_PREFIX}{engine_id}.{field}")
}

/// 校验结果面板停靠位置。
pub fn parse_inspector_placement(raw: &str) -> Option<&'static str> {
    match raw.trim() {
        "left" => Some("left"),
        "right" => Some("right"),
        "bottom" => Some("bottom"),
        _ => None,
    }
}
