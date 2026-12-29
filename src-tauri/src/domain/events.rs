//! 应用事件契约：低频通知走事件广播到各窗口，高频流（终端输出）走 Channel。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 事件名即序列化值；前端从生成的联合类型取用，不手写字符串。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub enum AppEvent {
    #[serde(rename = "appearance-changed")]
    AppearanceChanged,
    #[serde(rename = "script-changed")]
    ScriptChanged,
    /// 运行时健康记录变化（测试、真实运行、启动补测），无载荷
    #[serde(rename = "runtimes-changed")]
    RuntimesChanged,
}

impl AppEvent {
    pub fn name(self) -> &'static str {
        match self {
            Self::AppearanceChanged => "appearance-changed",
            Self::ScriptChanged => "script-changed",
            Self::RuntimesChanged => "runtimes-changed",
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

/// 前端窗口之间互发的事件名。后端不发也不收，事件名与载荷同样从这里导出。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub enum InterWindowEvent {
    /// 启动器窗口挂载完成，向主窗口要条目
    #[serde(rename = "launcher-ready")]
    LauncherReady,
    /// 主窗口把条目整份发给启动器窗口
    #[serde(rename = "launcher-items")]
    LauncherItems,
    /// 启动器窗口选定了条目
    #[serde(rename = "launcher-command")]
    LauncherCommand,
    /// 编辑器子窗口的未保存状态变了
    #[serde(rename = "editor-dirty")]
    EditorDirty,
    /// 截图覆盖窗选定了区域
    #[serde(rename = "screenshot-select")]
    ScreenshotSelect,
    /// 截图覆盖窗被取消（Esc 或右键）
    #[serde(rename = "screenshot-cancel")]
    ScreenshotCancel,
    /// 一层截图覆盖窗挂载完成；主窗口等各块屏幕都就绪了再一起显示
    #[serde(rename = "screenshot-ready")]
    ScreenshotReady,
    /// 结果浮层挂载完成，向主窗口要内容
    #[serde(rename = "ocr-popover-ready")]
    OcrPopoverReady,
    /// 主窗口把要显示的内容发给结果浮层
    #[serde(rename = "ocr-popover-show")]
    OcrPopoverShow,
    /// 结果浮层上的操作，由主窗口执行
    #[serde(rename = "ocr-popover-action")]
    OcrPopoverAction,
}

/// 快速启动器给主窗口下的指令。启动器只管输入与选择，执行一律由主窗口完成。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum LauncherCommand {
    /// 显示主窗口并进入工具
    #[ts(rename_all = "camelCase")]
    Tool { tool_id: String },
    /// 带上次参数后台运行，主窗口不抢前台
    #[ts(rename_all = "camelCase")]
    RunScript {
        #[ts(type = "number")]
        script_id: i64,
    },
    /// 显示主窗口并进入脚本的运行模式
    #[ts(rename_all = "camelCase")]
    OpenScript {
        #[ts(type = "number")]
        script_id: i64,
    },
    /// 打开某个工具里进行中的任务
    #[ts(rename_all = "camelCase")]
    OpenTask { tool_id: String, task_id: String },
    /// 壳或工具贡献的命令；`tool_id` 为空是壳自己的
    #[ts(rename_all = "camelCase")]
    Command {
        tool_id: Option<String>,
        command_id: String,
    },
    /// 进入系统设置；`section` 为空时不挑分区
    Settings { section: Option<String> },
}

#[cfg(test)]
mod tests {
    use super::LauncherCommand;

    #[test]
    fn command_serializes_with_a_camel_case_tag_and_fields() {
        let command = LauncherCommand::RunScript { script_id: 7 };
        let json = serde_json::to_string(&command).expect("serialize");
        assert_eq!(json, r#"{"kind":"runScript","scriptId":7}"#);
        let back: LauncherCommand = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, command);
    }
}

/// `editor-dirty` 载荷：主窗口自己不知道编辑器子窗口里有没有未保存的脚本，退出保护要点名它。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct EditorDirty {
    #[ts(type = "number")]
    pub script_id: i64,
    pub name: String,
    pub dirty: bool,
}

/// 结果浮层要显示的内容。浮层只管展示，文字与可用引擎都由主窗口备好。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrPopoverContent {
    pub engine: String,
    /// 识别中的浮层只显示进度，没有可操作的内容
    pub loading: bool,
    /// 识别出的全文；失败时为空
    pub text: String,
    /// 识别出的条目，每条能单独复制；浮层的分条视图按它排，识别中或失败时为空
    pub items: Vec<String>,
    /// 失败原因，已经整理成给人看的文字；成功时为空
    #[ts(optional)]
    pub error: Option<String>,
    /// 没配密钥：浮层给「去配置」，不给「重试」
    pub not_configured: bool,
    /// 可以换过去重识别的引擎（已配好密钥的），不含当前引擎
    pub other_engines: Vec<String>,
}

/// 结果浮层上的操作。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum OcrPopoverAction {
    /// 换引擎重识别这张图
    #[ts(rename_all = "camelCase")]
    UseEngine {
        engine: String,
    },
    /// 用当前引擎重识别
    Retry,
    Copy,
    /// 只复制分条视图里的某一条
    #[ts(rename_all = "camelCase")]
    CopyItem {
        index: u32,
    },
    /// 显示主窗口并在 OCR 工具里打开这条结果
    Open,
    /// 显示主窗口并直达当前引擎的配置卡片
    Configure,
    Close,
}
