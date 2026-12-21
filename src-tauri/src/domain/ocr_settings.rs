//! OCR 设置与引擎配置 DTO（ts-rs）。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum OcrFieldKind {
    Text,
    Password,
    Url,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrEngineFieldInfo {
    pub name: String,
    pub setting_key: String,
    pub required: bool,
    pub kind: OcrFieldKind,
    /// 该字段的密钥获取页面；无则设置 UI 不显示引导链接
    #[ts(optional)]
    pub help_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrEngineInfo {
    pub id: String,
    pub fields: Vec<OcrEngineFieldInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrSettingsBundle {
    /// 默认引擎
    pub active_engine: String,
    pub timeout_ms: String,
    pub inspector_placement: String,
    pub history_enabled: bool,
    /// 保留条数上限，0 = 不限
    pub history_limit: u32,
    /// 保留天数上限，0 = 不限
    pub history_days: u32,
    pub screenshot_copy: bool,
    pub engines: Vec<OcrEngineInfo>,
    pub values: HashMap<String, String>,
}

/// OCR 全局设置里与引擎无关的部分。引擎字段按引擎单独保存，见 `OcrEngineSettingsSave`。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrSettingsSave {
    pub active_engine: String,
    pub timeout_ms: String,
    pub inspector_placement: String,
    pub history_enabled: bool,
    pub history_limit: u32,
    pub history_days: u32,
    pub screenshot_copy: bool,
}

/// 某一个引擎的字段值，键是 setting 键（`ocr.engine.<id>.<field>`）。
/// 保存只动这一个引擎，默认引擎不跟着变；测试连接拿它当表单里的当前值。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrEngineSettingsSave {
    pub engine: String,
    pub values: HashMap<String, String>,
}

/// 测试连接的结果：拿内置样图真识别一次的耗时与识别出的文字。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrEngineTestResult {
    #[ts(type = "number")]
    pub elapsed_ms: u64,
    #[ts(type = "number")]
    pub word_count: usize,
    pub text: String,
}
