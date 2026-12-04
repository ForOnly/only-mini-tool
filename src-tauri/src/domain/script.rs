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
    /// 绑定的 venv（None = 跟随全局链）。
    #[ts(optional)]
    pub venv_name: Option<String>,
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
    #[ts(optional)]
    pub venv_name: Option<String>,
    pub env: HashMap<String, String>,
    pub params_schema: Vec<ScriptParamDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptsSettingsBundle {
    pub python_path: String,
    pub default_workspace: String,
    pub env_prefix: String,
    /// 全局启用的命名 venv（空 = 未启用）。
    pub venv: String,
    pub env: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptsSettingsSave {
    pub python_path: String,
    pub default_workspace: String,
    pub env_prefix: String,
    pub venv: String,
    pub env: HashMap<String, String>,
}

/// venv 列表条目（`list_script_venvs`）。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptVenvSummary {
    pub name: String,
    pub python_path: String,
    /// venv 的 Python 版本（读 `pyvenv.cfg` 的 `version =`；读不到为 None）。
    #[serde(default)]
    #[ts(optional)]
    pub python_version: Option<String>,
    /// true = 默认 workspace 下的 `.venv`（自动探测条目，非托管命名 venv）。
    pub workspace: bool,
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
    pub exit_code: Option<i32>,
    pub status: ScriptRunStatus,
    #[ts(type = "number")]
    pub duration_ms: u64,
    /// 进程输出；工具自身的状态（取消、超时）由 `status` 表达，不混进文本。
    pub stdout: String,
    pub stderr: String,
    /// 等效命令回显：解释器 + 脚本名 + 动态参数（非临时路径，仅供阅读/复制）。
    pub command: String,
    /// 脚本绑定的 venv 不存在、本次改用全局 Python 时的绑定名（界面提示用）。
    #[ts(optional)]
    pub bound_venv_missing: Option<String>,
}

/// 运行历史条目。只记「怎么跑的、结果如何」，不存输出正文。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunRecord {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub script_id: i64,
    pub started_at: String,
    #[ts(type = "number")]
    pub duration_ms: u64,
    pub status: ScriptRunStatus,
    #[ts(optional)]
    pub exit_code: Option<i32>,
    /// 实际提供解释器的 venv 引用；None = 全局 python
    #[ts(optional)]
    pub venv_ref: Option<String>,
    pub command: String,
    /// 本次运行的有效参数（默认值兜底后），重跑与「填入参数」用它
    pub params: HashMap<String, String>,
}

/// 运行过程中的流式输出事件（经 Channel 推给前端，只做实时预览）。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunEvent {
    pub stream: ScriptOutputStream,
    pub data: String,
}

/// 脚本的实际运行环境（复用 run 的 cwd/venv 解析链）：顶栏徽标与「终端」入口共用。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct ScriptRunEnv {
    /// 生效工作目录
    pub cwd: String,
    /// 实际生效的 venv 引用；None = 全局 Python
    #[ts(optional)]
    pub venv_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScriptOutputStream {
    Stdout,
    Stderr,
}
