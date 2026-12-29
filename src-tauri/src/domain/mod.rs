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
pub mod hotkey;
pub mod language;
pub mod ocr_history;
pub mod ocr_settings;
pub mod runtime;
pub mod script;
pub mod settings;
pub mod terminal;

pub use events::{
    AppEvent, EditorDirty, InterWindowEvent, LauncherCommand, OcrPopoverAction, OcrPopoverContent,
    ScriptChanged,
};
pub use hotkey::normalize_hotkey;

pub use language::{
    built_in_languages, FormatterKind, LanguageDef, LanguagePackage, LaunchStyle, LineEndings,
    ModuleKind,
};
pub use ocr_history::{
    OcrHistoryEntry, OcrHistoryQuery, OcrHistorySource, OcrOutcome, ScreenRegion,
};
pub use ocr_settings::{
    OcrEngineFieldInfo, OcrEngineInfo, OcrEngineSettingsSave, OcrEngineTestResult, OcrFieldKind,
    OcrSettingsBundle, OcrSettingsSave,
};
pub use runtime::{
    program_key, same_program, split_args, DetectedProgram, DetectedSave, RuntimeDto, RuntimeSave,
};
pub use script::{
    is_truthy, OutputTruncation, PackageLanguage, ScriptCreate, ScriptDto, ScriptLastRun,
    ScriptOutputStream, ScriptPackage, ScriptParamDef, ScriptParamPassAs, ScriptParamType,
    ScriptPathMode, ScriptRunEnv, ScriptRunEvent, ScriptRunOutput, ScriptRunRecord,
    ScriptRunRequest, ScriptRunResult, ScriptRunStatus, ScriptSummary, ScriptUpdate,
    ScriptsSettingsBundle, ScriptsSettingsSave,
};
pub use settings::system::{
    AutostartStatus, CloseBehavior, NotificationState, DEFAULT_APP_HOTKEY_LAUNCHER,
    DEFAULT_APP_HOTKEY_SCREENSHOT, LOCALES, SETTING_APP_AUTOSTART, SETTING_APP_CLOSE_BEHAVIOR,
    SETTING_APP_HOTKEY_LAUNCHER, SETTING_APP_HOTKEY_SCREENSHOT, SETTING_APP_NOTIFY_ENABLED,
    SETTING_APP_NOTIFY_OCR, SETTING_APP_NOTIFY_SCRIPT, SETTING_APP_NOTIFY_UPDATE,
    SETTING_APP_SHOW_WINDOW_NEXT_START,
};
pub use settings::{
    engine_setting_key, parse_inspector_placement, DEFAULT_OCR_ACTIVE_ENGINE,
    DEFAULT_OCR_HISTORY_DAYS, DEFAULT_OCR_HISTORY_LIMIT, DEFAULT_OCR_INSPECTOR_PLACEMENT,
    DEFAULT_OCR_TIMEOUT_MS, DEFAULT_SCRIPTS_ENV_JSON, DEFAULT_SCRIPTS_ENV_PREFIX,
    DEFAULT_SCRIPTS_SAVE_OUTPUT, DEFAULT_SCRIPTS_TIMEOUT_MS, MAX_OCR_HISTORY_DAYS,
    MAX_OCR_HISTORY_LIMIT, MAX_SCRIPTS_TIMEOUT_MS, MIN_SCRIPTS_TIMEOUT_MS, OCR_ENGINE_KEY_PREFIX,
    OCR_SETTINGS_VERSION, SETTING_DEBUG_ENABLED, SETTING_OCR_ACTIVE_ENGINE,
    SETTING_OCR_HISTORY_DAYS, SETTING_OCR_HISTORY_ENABLED, SETTING_OCR_HISTORY_LIMIT,
    SETTING_OCR_INSPECTOR_PLACEMENT, SETTING_OCR_SCREENSHOT_COPY, SETTING_OCR_SECRETS_MIGRATED,
    SETTING_OCR_SECRETS_WIPED, SETTING_OCR_SETTINGS_VERSION, SETTING_OCR_TIMEOUT_MS,
    SETTING_SCRIPTS_DEFAULT_WORKSPACE, SETTING_SCRIPTS_ENV_JSON, SETTING_SCRIPTS_ENV_PREFIX,
    SETTING_SCRIPTS_SAVE_OUTPUT, SETTING_SCRIPTS_TIMEOUT_MS, SETTING_UI_LOCALE, SETTING_UI_THEME,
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
    InterWindowEvent,
    LauncherCommand,
    EditorDirty,
    CloseBehavior,
    AutostartStatus,
    NotificationState,
    OcrRect,
    OcrWord,
    OcrResult,
    OcrFieldKind,
    OcrEngineFieldInfo,
    OcrEngineInfo,
    OcrSettingsBundle,
    OcrSettingsSave,
    OcrEngineSettingsSave,
    OcrEngineTestResult,
    OcrHistorySource,
    ScreenRegion,
    OcrOutcome,
    OcrHistoryEntry,
    OcrHistoryQuery,
    OcrPopoverContent,
    OcrPopoverAction,
    LineEndings,
    LaunchStyle,
    ModuleKind,
    FormatterKind,
    LanguageDef,
    RuntimeDto,
    RuntimeSave,
    DetectedProgram,
    DetectedSave,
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
    ScriptRunRequest,
    ScriptRunResult,
    ScriptRunRecord,
    ScriptOutputStream,
    ScriptRunEvent,
    OutputTruncation,
    ScriptRunOutput,
    ScriptRunEnv,
    TerminalCreatePayload,
    TerminalInfo,
    TerminalEventKind,
    TerminalEvent,
);
