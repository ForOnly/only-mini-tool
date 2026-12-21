//! 脚本库全局 settings 键（scripts.*）。

pub const SETTING_SCRIPTS_DEFAULT_WORKSPACE: &str = "scripts.default_workspace";
pub const SETTING_SCRIPTS_ENV_JSON: &str = "scripts.env_json";
pub const SETTING_SCRIPTS_ENV_PREFIX: &str = "scripts.env_prefix";
pub const SETTING_SCRIPTS_TIMEOUT_MS: &str = "scripts.timeout_ms";
pub const SETTING_SCRIPTS_SAVE_OUTPUT: &str = "scripts.save_output";

pub const DEFAULT_SCRIPTS_ENV_JSON: &str = "{}";
pub const DEFAULT_SCRIPTS_ENV_PREFIX: &str = "PARAM_";
pub const DEFAULT_SCRIPTS_TIMEOUT_MS: i64 = 5 * 60 * 1000;
/// 超时的合法范围：1 秒到 24 小时
pub const MIN_SCRIPTS_TIMEOUT_MS: i64 = 1_000;
pub const MAX_SCRIPTS_TIMEOUT_MS: i64 = 24 * 60 * 60 * 1000;
pub const DEFAULT_SCRIPTS_SAVE_OUTPUT: &str = "true";
