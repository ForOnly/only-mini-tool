//! OCR 识别历史与截图取图的 DTO（ts-rs）。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{OcrResult, OcrWord};

/// 识别结果的来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum OcrHistorySource {
    File,
    Paste,
    Screenshot,
    Batch,
}

impl OcrHistorySource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Paste => "paste",
            Self::Screenshot => "screenshot",
            Self::Batch => "batch",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "file" => Some(Self::File),
            "paste" => Some(Self::Paste),
            "screenshot" => Some(Self::Screenshot),
            "batch" => Some(Self::Batch),
            _ => None,
        }
    }
}

/// 虚拟屏幕上的物理像素矩形。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScreenRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// 一次识别的完整结果。`history_id` 是它入库后的行 id，历史库关着时为空。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrOutcome {
    pub result: OcrResult,
    #[ts(optional, type = "number")]
    pub history_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrHistoryEntry {
    #[ts(type = "number")]
    pub id: i64,
    pub created_at: String,
    pub source: OcrHistorySource,
    pub engine: String,
    /// 历史库里的原图，绝对路径；前端经 asset 协议取图
    pub image_path: String,
    pub width: u32,
    pub height: u32,
    pub text: String,
    pub words: Vec<OcrWord>,
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
}

/// 历史列表的查询条件：`search` 按全文模糊匹配，空 = 不筛。
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrHistoryQuery {
    #[ts(optional)]
    pub search: Option<String>,
    pub limit: u32,
}
