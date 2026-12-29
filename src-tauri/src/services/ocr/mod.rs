//! OCR 引擎抽象、内置引擎、临时文件、识别历史与截图取图。

mod config;
mod engines;
mod history;
mod registry;
mod screenshot;
mod secrets;
mod service;
mod temp;
#[cfg(windows)]
mod win_clipboard;

pub use history::OcrHistoryService;
pub use registry::OcrRegistry;
pub use secrets::{migrate_legacy_secrets, wipe_engine_secrets_on_schema_reset};
pub use service::OcrService;
