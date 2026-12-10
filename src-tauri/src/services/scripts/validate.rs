//! 脚本库校验（service 层纯函数）。
//!
//! 错误一律带码：前端按 `errors.scripts.<码>` 取文案，`message` 作为 `{detail}` 插值，
//! 所以 message 只放被点名的东西（key、名称）或技术细节，不写整句提示。

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::domain::{ScriptParamDef, ScriptParamType};
use crate::errors::AppError;

/// param key 长度上限。
const PARAM_KEY_MAX_LEN: usize = 64;

/// 合法 param key：字母/下划线开头，仅 ASCII 字母数字下划线，长度 ≤64。
/// 同时满足 env 注入（`PARAM_{大写}`）与 argv 选项（`--key`）的安全。
fn is_valid_param_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    key.len() <= PARAM_KEY_MAX_LEN && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// name 归一化 + 非空校验，返回 trim 后的值。
pub fn validate_name(name: &str) -> Result<String, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::coded("scripts.name_required", ""));
    }
    Ok(trimmed.to_string())
}

/// env 参数前缀校验：非空、`^[A-Za-z_][A-Za-z0-9_]{0,31}$`（env 名安全；
/// 禁止空前缀——裸 KEY 大写后会与真实 env 碰撞，如 `path` → `PATH`）。
pub fn validate_env_prefix(prefix: &str) -> Result<String, AppError> {
    let trimmed = prefix.trim();
    let valid = {
        let mut chars = trimmed.chars();
        matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
            && trimmed.len() <= 32
            && trimmed
                .chars()
                .skip(1)
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    if !valid {
        return Err(AppError::coded("scripts.env_prefix_invalid", trimmed));
    }
    Ok(trimmed.to_string())
}

/// Workspace 校验：可空；非空必须是绝对路径——相对路径按应用进程的 cwd 解析，
/// 安装版和便携版的启动位置不同，落到哪里不可预期。返回 trim 后的值。
pub fn validate_workspace(path: &str) -> Result<String, AppError> {
    let trimmed = path.trim();
    if !trimmed.is_empty() && !Path::new(trimmed).is_absolute() {
        return Err(AppError::coded("scripts.workspace_not_absolute", trimmed));
    }
    Ok(trimmed.to_string())
}

/// 保存时校验参数 schema：key 字符集/去重、select 必须有 options、default 与类型匹配。
pub fn validate_params_schema(schema: &[ScriptParamDef]) -> Result<(), AppError> {
    let mut keys = HashSet::new();
    for def in schema {
        let key = def.key.trim();
        if key.is_empty() {
            return Err(AppError::coded("scripts.param_key_required", ""));
        }
        if !is_valid_param_key(key) {
            return Err(AppError::coded("scripts.param_key_invalid", key));
        }
        // Python 关键字拒绝（参数模块 dataclass 字段名合法性；存量数据防御性 codegen 加 _）
        if super::prepare::is_python_keyword(key) {
            return Err(AppError::coded("scripts.param_key_python_keyword", key));
        }
        if !keys.insert(key.to_string()) {
            return Err(AppError::coded("scripts.param_key_duplicate", key));
        }
        if matches!(def.param_type, ScriptParamType::Select) && def.options.is_empty() {
            return Err(AppError::coded("scripts.select_needs_options", key));
        }
        validate_default(def)?;
    }
    Ok(())
}

/// default 若存在必须与参数类型匹配（number 可解析、select 必须是选项之一）。
fn validate_default(def: &ScriptParamDef) -> Result<(), AppError> {
    let Some(default) = def
        .default_value
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(());
    };
    match def.param_type {
        ScriptParamType::Number if default.parse::<f64>().is_err() => {
            return Err(AppError::coded("scripts.default_mismatch", &def.key));
        }
        ScriptParamType::Select if !def.options.iter().any(|o| o == default) => {
            return Err(AppError::coded("scripts.default_mismatch", &def.key));
        }
        _ => {}
    }
    Ok(())
}

/// 运行时校验（在 default 兜底后的有效值上执行）。
pub fn validate_run_params(
    schema: &[ScriptParamDef],
    params: &HashMap<String, String>,
) -> Result<(), AppError> {
    for def in schema {
        let raw = params.get(&def.key).map(|s| s.as_str()).unwrap_or("");
        if def.required
            && raw.trim().is_empty()
            && !matches!(def.param_type, ScriptParamType::Boolean)
        {
            return Err(AppError::coded("scripts.param_required_missing", &def.key));
        }
        if matches!(def.param_type, ScriptParamType::Number)
            && !raw.trim().is_empty()
            && raw.trim().parse::<f64>().is_err()
        {
            return Err(AppError::coded("scripts.param_not_number", &def.key));
        }
        if matches!(def.param_type, ScriptParamType::Select)
            && !raw.is_empty()
            && !def.options.iter().any(|o| o == raw)
        {
            return Err(AppError::coded("scripts.param_invalid_option", &def.key));
        }
    }
    Ok(())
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
    use super::*;

    fn def(
        key: &str,
        param_type: ScriptParamType,
        pass_as: crate::domain::ScriptParamPassAs,
    ) -> ScriptParamDef {
        ScriptParamDef {
            key: key.into(),
            label: key.into(),
            param_type,
            required: false,
            default_value: None,
            options: Vec::new(),
            path_mode: None,
            pass_as,
        }
    }

    /// 校验错误必须带码，返回该码
    fn code_of<T: std::fmt::Debug>(result: Result<T, AppError>) -> &'static str {
        match result.expect_err("must be rejected") {
            AppError::Coded { code, .. } => code,
            other => panic!("expected coded error, got {other:?}"),
        }
    }

    #[test]
    fn name_is_trimmed_and_required() {
        assert_eq!(validate_name("  hello  ").unwrap(), "hello");
        assert_eq!(code_of(validate_name("   ")), "scripts.name_required");
    }

    #[test]
    fn env_prefix_rules() {
        assert_eq!(validate_env_prefix(" PARAM_ ").unwrap(), "PARAM_");
        assert_eq!(validate_env_prefix("X").unwrap(), "X");
        assert_eq!(validate_env_prefix("_a1").unwrap(), "_a1");

        for bad in [
            "",
            "  ",
            "1A",
            "PA-RAM",
            "PA RAM",
            "前缀",
            "P$",
            "P".repeat(33).as_str(),
        ] {
            assert_eq!(
                code_of(validate_env_prefix(bad)),
                "scripts.env_prefix_invalid",
                "prefix {bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn workspace_must_be_absolute_when_set() {
        assert_eq!(validate_workspace("").unwrap(), "");
        assert_eq!(validate_workspace("  ").unwrap(), "");

        let absolute = std::env::temp_dir().to_string_lossy().into_owned();
        assert_eq!(validate_workspace(&absolute).unwrap(), absolute);

        for bad in ["ws", "  ws\\demo  ", "C:demo", "\\rooted"] {
            assert_eq!(
                code_of(validate_workspace(bad)),
                "scripts.workspace_not_absolute"
            );
        }
    }

    #[test]
    fn param_key_charset_rules() {
        assert!(validate_params_schema(&[def(
            "a",
            ScriptParamType::String,
            crate::domain::ScriptParamPassAs::Env
        )])
        .is_ok());
        assert!(validate_params_schema(&[def(
            "_x9",
            ScriptParamType::String,
            crate::domain::ScriptParamPassAs::Env
        )])
        .is_ok());
        let long_key = "k".repeat(64);
        assert!(validate_params_schema(&[def(
            &long_key,
            ScriptParamType::String,
            crate::domain::ScriptParamPassAs::Env
        )])
        .is_ok());

        for bad in ["9a", "my-key", "my key", "键", "a$b"] {
            assert_eq!(
                code_of(validate_params_schema(&[def(
                    bad,
                    ScriptParamType::String,
                    crate::domain::ScriptParamPassAs::Env
                )])),
                "scripts.param_key_invalid",
                "key {bad:?} should be rejected"
            );
        }
        let over = "k".repeat(65);
        assert_eq!(
            code_of(validate_params_schema(&[def(
                &over,
                ScriptParamType::String,
                crate::domain::ScriptParamPassAs::Env
            )])),
            "scripts.param_key_invalid"
        );
        assert_eq!(
            code_of(validate_params_schema(&[def(
                "",
                ScriptParamType::String,
                crate::domain::ScriptParamPassAs::Env
            )])),
            "scripts.param_key_required"
        );
        assert_eq!(
            code_of(validate_params_schema(&[def(
                "class",
                ScriptParamType::String,
                crate::domain::ScriptParamPassAs::Env
            )])),
            "scripts.param_key_python_keyword"
        );
    }

    #[test]
    fn duplicate_and_select_rules() {
        let d = def(
            "k",
            ScriptParamType::String,
            crate::domain::ScriptParamPassAs::Env,
        );
        assert_eq!(
            code_of(validate_params_schema(&[d.clone(), d])),
            "scripts.param_key_duplicate"
        );

        let mut s = def(
            "s",
            ScriptParamType::Select,
            crate::domain::ScriptParamPassAs::Env,
        );
        assert_eq!(
            code_of(validate_params_schema(&[s.clone()])),
            "scripts.select_needs_options"
        );
        s.options = vec!["a".into(), "b".into()];
        assert!(validate_params_schema(&[s]).is_ok());
    }

    #[test]
    fn default_must_match_type() {
        let mut n = def(
            "n",
            ScriptParamType::Number,
            crate::domain::ScriptParamPassAs::Env,
        );
        n.default_value = Some("abc".into());
        assert_eq!(
            code_of(validate_params_schema(&[n.clone()])),
            "scripts.default_mismatch"
        );
        n.default_value = Some("3.14".into());
        assert!(validate_params_schema(&[n]).is_ok());

        let mut s = def(
            "s",
            ScriptParamType::Select,
            crate::domain::ScriptParamPassAs::Env,
        );
        s.options = vec!["a".into(), "b".into()];
        s.default_value = Some("c".into());
        assert_eq!(
            code_of(validate_params_schema(&[s.clone()])),
            "scripts.default_mismatch"
        );
        s.default_value = Some("b".into());
        assert!(validate_params_schema(&[s]).is_ok());
    }

    #[test]
    fn run_param_rules() {
        let mut req = def(
            "r",
            ScriptParamType::String,
            crate::domain::ScriptParamPassAs::Env,
        );
        req.required = true;
        let mut num = def(
            "n",
            ScriptParamType::Number,
            crate::domain::ScriptParamPassAs::Env,
        );
        num.default_value = None;
        let mut sel = def(
            "s",
            ScriptParamType::Select,
            crate::domain::ScriptParamPassAs::Env,
        );
        sel.options = vec!["a".into(), "b".into()];
        let schema = vec![req, num, sel];

        let ok = HashMap::from([
            ("r".to_string(), "v".to_string()),
            ("n".to_string(), "10".to_string()),
            ("s".to_string(), "a".to_string()),
        ]);
        assert!(validate_run_params(&schema, &ok).is_ok());

        let missing = HashMap::from([("n".to_string(), "1".to_string())]);
        assert_eq!(
            code_of(validate_run_params(&schema, &missing)),
            "scripts.param_required_missing"
        );

        let bad_num = HashMap::from([
            ("r".to_string(), "v".to_string()),
            ("n".to_string(), "x".to_string()),
        ]);
        assert_eq!(
            code_of(validate_run_params(&schema, &bad_num)),
            "scripts.param_not_number"
        );

        let bad_opt = HashMap::from([
            ("r".to_string(), "v".to_string()),
            ("s".to_string(), "z".to_string()),
        ]);
        assert_eq!(
            code_of(validate_run_params(&schema, &bad_opt)),
            "scripts.param_invalid_option"
        );
    }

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
