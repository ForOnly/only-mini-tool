//! 脚本库 DTO（ts-rs 导出）。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScriptParamType {
    String,
    Number,
    Boolean,
    Select,
    Path,
    /// 多行文本
    Text,
    /// 掩码显示的取值：不能走命令行通道，不进运行历史
    Secret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScriptParamPassAs {
    Env,
    Arg,
    /// 以类型化 JSON 文档写入子进程 stdin（脚本 `json.load(sys.stdin)` 读取）。
    Stdin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScriptPathMode {
    File,
    Dir,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptParamDef {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub param_type: ScriptParamType,
    #[serde(default)]
    pub required: bool,
    #[serde(default, rename = "default")]
    #[ts(optional)]
    pub default_value: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    /// 只决定参数值的浏览按钮选文件还是选目录；后端不读。
    #[ts(optional)]
    pub path_mode: Option<ScriptPathMode>,
    pub pass_as: ScriptParamPassAs,
    /// 显示在输入框下方的说明；后端不读。
    #[ts(optional)]
    pub description: Option<String>,
    /// number 的最小值、最大值、步长，只在表单侧校验和提示。
    #[ts(optional)]
    pub min: Option<f64>,
    #[ts(optional)]
    pub max: Option<f64>,
    #[ts(optional)]
    pub step: Option<f64>,
}

/// 运行结束状态：exit 0 为 completed，其余非零退出为 failed；
/// cancelled / timedOut 由工具终止进程。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScriptRunStatus {
    Completed,
    Failed,
    Cancelled,
    TimedOut,
}

impl ScriptRunStatus {
    /// 进程自然结束时的状态：exit 0 算完成，其余（含没有退出码）算失败。
    pub fn from_exit(code: Option<i32>) -> Self {
        if code == Some(0) {
            Self::Completed
        } else {
            Self::Failed
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            "timedOut" => Some(Self::TimedOut),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timedOut",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptSummary {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub description: String,
    pub updated_at: String,
    /// 所属语言（`languages.id`）
    pub language_id: String,
    /// 固定到列表最前
    pub pinned: bool,
    /// 绑定的全局快捷键（规范写法）；没绑为 None
    #[ts(optional)]
    pub hotkey: Option<String>,
    /// 最近一次运行（没跑过为 None）
    #[ts(optional)]
    pub last_run: Option<ScriptLastRun>,
}

/// 列表卡片上的「上次运行」摘要。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptLastRun {
    pub status: ScriptRunStatus,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub description: String,
    pub body: String,
    #[ts(optional)]
    pub workspace_path: Option<String>,
    /// 所属语言（`languages.id`）
    pub language_id: String,
    /// 固定到列表最前
    pub pinned: bool,
    /// 绑定的全局快捷键（规范写法）；没绑为 None
    #[ts(optional)]
    pub hotkey: Option<String>,
    /// 单脚本的超时覆盖（毫秒）；None = 跟随全局默认
    #[ts(optional, type = "number")]
    pub timeout_ms: Option<i64>,
    /// 绑定的运行时（None = 跟随语言的默认运行时）
    #[ts(optional, type = "number")]
    pub runtime_id: Option<i64>,
    pub env: HashMap<String, String>,
    pub params_schema: Vec<ScriptParamDef>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptCreate {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub body: String,
    pub language_id: String,
    /// 新建时一并带上参数定义（示例脚本）；没传就是没有参数
    #[serde(default)]
    pub params_schema: Vec<ScriptParamDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptUpdate {
    pub name: String,
    pub description: String,
    pub body: String,
    #[ts(optional)]
    pub workspace_path: Option<String>,
    pub language_id: String,
    /// 绑定的全局快捷键（规范写法）；None 或空串 = 不绑
    #[ts(optional)]
    pub hotkey: Option<String>,
    /// 单脚本的超时覆盖（毫秒）；None = 跟随全局默认
    #[ts(optional, type = "number")]
    pub timeout_ms: Option<i64>,
    /// 必须与脚本同语言
    #[ts(optional, type = "number")]
    pub runtime_id: Option<i64>,
    pub env: HashMap<String, String>,
    pub params_schema: Vec<ScriptParamDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptsSettingsBundle {
    pub default_workspace: String,
    pub env_prefix: String,
    pub env: HashMap<String, String>,
    #[ts(type = "number")]
    pub timeout_ms: i64,
    /// 运行结束后是否保存输出快照（历史里回看用）
    pub save_output: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptsSettingsSave {
    pub default_workspace: String,
    pub env_prefix: String,
    pub env: HashMap<String, String>,
    #[ts(type = "number")]
    pub timeout_ms: i64,
    pub save_output: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunRequest {
    #[ts(type = "number")]
    pub script_id: i64,
    /// 表单取值，统一为字符串（boolean 用 "true"/"false"）。
    pub params: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunResult {
    /// 本次运行的标识，输出快照按它存放
    pub run_id: String,
    pub exit_code: Option<i32>,
    pub status: ScriptRunStatus,
    #[ts(type = "number")]
    pub duration_ms: u64,
    /// 进程输出；工具自身的状态（取消、超时）由 `status` 表达，不混进文本。
    pub stdout: String,
    pub stderr: String,
    /// 输出超过上限时中段被丢弃，这里记原总量与保留量
    #[ts(optional)]
    pub stdout_truncation: Option<OutputTruncation>,
    #[ts(optional)]
    pub stderr_truncation: Option<OutputTruncation>,
    /// 等效命令回显：程序 + 前缀参数 + 脚本名 + 动态参数（非临时路径，仅供阅读/复制）。
    pub command: String,
}

/// 某一路输出被截断的幅度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OutputTruncation {
    /// 进程实际输出的字节数
    #[ts(type = "number")]
    pub total_bytes: i64,
    /// 保留下来的字节数
    #[ts(type = "number")]
    pub kept_bytes: i64,
}

/// 一次运行的输出正文：运行结果与历史快照共用同一形态。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunOutput {
    pub stdout: String,
    pub stderr: String,
    #[ts(optional)]
    pub stdout_truncation: Option<OutputTruncation>,
    #[ts(optional)]
    pub stderr_truncation: Option<OutputTruncation>,
}

/// 运行历史条目：记「怎么跑的、结果如何」。输出正文另存快照文件，`has_output` 表示文件还在。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunRecord {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub script_id: i64,
    /// 迁移前的旧记录没有
    #[ts(optional)]
    pub run_id: Option<String>,
    pub started_at: String,
    #[ts(type = "number")]
    pub duration_ms: u64,
    pub status: ScriptRunStatus,
    #[ts(optional)]
    pub exit_code: Option<i32>,
    /// 实际使用的运行时名称；迁移前的旧记录可能为空
    #[ts(optional)]
    pub runtime_ref: Option<String>,
    pub command: String,
    /// 本次运行的有效参数（默认值兜底后），重跑与「填入参数」用它
    pub params: HashMap<String, String>,
    pub has_output: bool,
}

/// 运行过程中的流式输出事件（经 Channel 推给前端，只做实时预览）。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunEvent {
    pub stream: ScriptOutputStream,
    pub data: String,
}

/// 脚本的实际运行环境：顶栏徽标与「终端」入口共用。
/// 运行时未解析出来（语言没有默认运行时）时 `runtimeId` 为空，不在这里报错，点运行才报。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunEnv {
    /// 生效工作目录
    pub cwd: String,
    #[ts(optional, type = "number")]
    pub runtime_id: Option<i64>,
    #[ts(optional)]
    pub runtime_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScriptOutputStream {
    Stdout,
    Stderr,
}

/// 脚本包（导入导出的文件格式）。只带脚本自身与它用的语言定义，不带运行时路径和 workspace：
/// 那些是本机的东西，导入后跟随语言默认运行时与全局默认 workspace。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptPackage {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub description: String,
    pub language: PackageLanguage,
    /// 单脚本的超时覆盖（毫秒）；没有或跟随全局默认时为 None
    #[serde(default)]
    pub timeout_ms: Option<i64>,
    pub params_schema: Vec<ScriptParamDef>,
    pub env: HashMap<String, String>,
    pub body: String,
}

/// 包里的语言：内置语言只记 id；自定义语言带上整份定义，目标机器没有时按它创建。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageLanguage {
    pub id: String,
    pub definition: Option<super::LanguageDef>,
}

/// 宽容布尔解析（表单值可能是 "true"/"false"，也可能来自 API 的 "1"/"yes"）。
pub fn is_truthy(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::is_truthy;

    #[test]
    fn truthy_values() {
        for yes in ["1", "true", "TRUE", " yes ", "On"] {
            assert!(is_truthy(yes));
        }
        for no in ["", "0", "false", "no", "off", "2"] {
            assert!(!is_truthy(no));
        }
    }
}
