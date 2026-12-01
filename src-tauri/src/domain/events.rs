//! 应用事件契约：低频通知走事件广播到各窗口，高频流（终端输出）走 Channel。

use serde::Serialize;
use ts_rs::TS;

/// 事件名即序列化值；前端从生成的联合类型取用，不手写字符串。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub enum AppEvent {
    #[serde(rename = "appearance-changed")]
    AppearanceChanged,
    #[serde(rename = "script-changed")]
    ScriptChanged,
}

impl AppEvent {
    pub fn name(self) -> &'static str {
        match self {
            Self::AppearanceChanged => "appearance-changed",
            Self::ScriptChanged => "script-changed",
        }
    }
}

/// `script-changed` 载荷：某窗口增删改了脚本，其他窗口据此决定是否刷新。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptChanged {
    #[ts(type = "number")]
    pub script_id: i64,
    /// 发起变更的窗口 label，接收方据此跳过自己触发的变更
    pub origin: String,
}
