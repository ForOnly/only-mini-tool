use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UiTheme {
    System,
    Light,
    Dark,
}

impl UiTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn resolve(self, os: ColorScheme) -> ColorScheme {
        match self {
            Self::Light => ColorScheme::Light,
            Self::Dark => ColorScheme::Dark,
            Self::System => os,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ColorScheme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct AppearanceDto {
    pub preference: UiTheme,
    pub resolved: ColorScheme,
}

/// 图片像素坐标矩形（百度 location 归一）。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrWord {
    pub text: String,
    pub rect: OcrRect,
    #[ts(optional)]
    pub confidence: Option<f64>,
    #[ts(optional)]
    pub line: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct OcrResult {
    pub engine: String,
    pub words: Vec<OcrWord>,
    pub text: String,
}

pub mod events;
pub mod ocr_settings;
pub mod script;
pub mod settings;
pub mod terminal;

pub use events::{AppEvent, ScriptChanged};

pub use ocr_settings::{
    OcrEngineFieldInfo, OcrEngineInfo, OcrFieldKind, OcrSettingsBundle, OcrSettingsSave,
};
pub use script::{
    ScriptCreate, ScriptDto, ScriptLastRun, ScriptOutputStream, ScriptParamDef, ScriptParamPassAs,
    ScriptParamType, ScriptPathMode, ScriptRunEnv, ScriptRunEvent, ScriptRunRecord,
    ScriptRunRequest, ScriptRunResult, ScriptRunStatus, ScriptSummary, ScriptUpdate,
    ScriptVenvSummary, ScriptsSettingsBundle, ScriptsSettingsSave,
};
pub use settings::{
    engine_setting_key, parse_inspector_placement, DEFAULT_OCR_ACTIVE_ENGINE,
    DEFAULT_OCR_INSPECTOR_PLACEMENT, DEFAULT_OCR_TIMEOUT_MS, DEFAULT_SCRIPTS_ENV_JSON,
    DEFAULT_SCRIPTS_ENV_PREFIX, DEFAULT_SCRIPTS_PYTHON_PATH, OCR_ENGINE_KEY_PREFIX,
    OCR_SETTINGS_VERSION, SETTING_DEBUG_ENABLED, SETTING_OCR_ACTIVE_ENGINE,
    SETTING_OCR_INSPECTOR_PLACEMENT, SETTING_OCR_SETTINGS_VERSION, SETTING_OCR_TIMEOUT_MS,
    SETTING_SCRIPTS_DEFAULT_WORKSPACE, SETTING_SCRIPTS_ENV_JSON, SETTING_SCRIPTS_ENV_PREFIX,
    SETTING_SCRIPTS_PYTHON_PATH, SETTING_SCRIPTS_VENV, SETTING_UI_THEME,
};
pub use terminal::{TerminalCreatePayload, TerminalEvent, TerminalEventKind, TerminalInfo};

/// 导出清单（唯一来源）：ts-rs 按类型名命名文件，index.ts 由同一份清单生成
macro_rules! ts_exports {
    ($($t:ident),* $(,)?) => {
        pub fn export_all_ts(out_dir: &std::path::Path) {
            let _ = std::fs::create_dir_all(out_dir);
            $( $t::export_all_to(out_dir).expect(concat!("export ", stringify!($t))); )*
            let index: String = [$((stringify!($t)),)*]
                .iter()
                .map(|name| format!("export type {{ {name} }} from \"./{name}\";\n"))
                .collect();
            std::fs::write(out_dir.join("index.ts"), index).expect("write index.ts");
        }
    };
}

ts_exports!(
    UiTheme,
    ColorScheme,
    AppearanceDto,
    AppEvent,
    ScriptChanged,
    OcrRect,
    OcrWord,
    OcrResult,
    OcrFieldKind,
    OcrEngineFieldInfo,
    OcrEngineInfo,
    OcrSettingsBundle,
    OcrSettingsSave,
    ScriptParamType,
    ScriptParamPassAs,
    ScriptPathMode,
    ScriptParamDef,
    ScriptRunStatus,
    ScriptLastRun,
    ScriptSummary,
    ScriptDto,
    ScriptCreate,
    ScriptUpdate,
    ScriptsSettingsBundle,
    ScriptsSettingsSave,
    ScriptVenvSummary,
    ScriptRunRequest,
    ScriptRunResult,
    ScriptRunRecord,
    ScriptOutputStream,
    ScriptRunEvent,
    ScriptRunEnv,
    TerminalCreatePayload,
    TerminalInfo,
    TerminalEventKind,
    TerminalEvent,
);
