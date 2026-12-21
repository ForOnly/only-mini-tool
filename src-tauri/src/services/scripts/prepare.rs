//! 脚本运行准备（纯函数，可测）：有效参数、三通道投影、env 合并、cwd 解析。
//! 按语言落临时文件、拼命令在 `services::languages::launch`。

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::domain::{is_truthy, ScriptParamDef, ScriptParamPassAs, ScriptParamType};
use crate::infrastructure::process::set_env;

/// 参数有效值：key 缺失或空串时回退 default（与前端 `applyDefaultsFromSchema` 语义一致）。
pub fn effective_params(
    schema: &[ScriptParamDef],
    params: &HashMap<String, String>,
) -> HashMap<String, String> {
    schema
        .iter()
        .map(|def| {
            let value = params
                .get(&def.key)
                .map(|s| s.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    def.default_value
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or("")
                .to_string();
            (def.key.clone(), value)
        })
        .collect()
}

/// 写进运行历史的参数：去掉 secret，回看与重跑时得重新填。
/// 等效命令只列命令行参数，secret 不允许走命令行，那里本来就不会出现。
pub fn recorded_params(
    schema: &[ScriptParamDef],
    effective: &HashMap<String, String>,
) -> HashMap<String, String> {
    effective
        .iter()
        .filter(|(key, _)| {
            !schema
                .iter()
                .any(|def| def.key == **key && matches!(def.param_type, ScriptParamType::Secret))
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// 参数投影结果：env 注入项（`PARAM_*`）、argv 动态项（`--key value`）、stdin JSON 文档。
///
/// `passAs=stdin` 的参数只进 JSON 文档，不进 env/argv。
#[derive(Debug, Default)]
pub struct ProjectedParams {
    pub envs: Vec<(String, String)>,
    pub args: Vec<String>,
    pub stdin: Map<String, Value>,
}

/// 三通道投影，对所有语言一样：env 变量、命令行 `--key value`、stdin JSON。
pub fn project_params(
    schema: &[ScriptParamDef],
    params: &HashMap<String, String>,
    env_prefix: &str,
) -> ProjectedParams {
    let mut out = ProjectedParams::default();
    for def in schema {
        let raw = params.get(&def.key).cloned().unwrap_or_default();
        match def.pass_as {
            ScriptParamPassAs::Env => {
                let env_key = format!("{prefix}{}", def.key.to_uppercase(), prefix = env_prefix);
                let value = if matches!(def.param_type, ScriptParamType::Boolean) {
                    if is_truthy(&raw) {
                        "1".into()
                    } else {
                        "0".into()
                    }
                } else {
                    raw
                };
                out.envs.push((env_key, value));
            }
            ScriptParamPassAs::Arg => match def.param_type {
                ScriptParamType::Boolean => {
                    if is_truthy(&raw) {
                        out.args.push(format!("--{}", def.key));
                    }
                }
                _ => {
                    if !raw.is_empty() || def.required {
                        out.args.push(format!("--{}", def.key));
                        out.args.push(raw);
                    }
                }
            },
            ScriptParamPassAs::Stdin => {
                // boolean 有天然零值，始终写入；其余空值省略（required 已由校验保证非空）
                let include = match def.param_type {
                    ScriptParamType::Boolean => true,
                    _ => !raw.is_empty(),
                };
                if include {
                    out.stdin.insert(def.key.clone(), stdin_value(def, &raw));
                }
            }
        }
    }
    out
}

/// stdin JSON 值投影。number 整数优先（`"10"`→`10` 而非 `10.0`，
/// 避免 Python 侧 `range(10.0)` 报错），小数回退 f64。
fn stdin_value(def: &ScriptParamDef, raw: &str) -> Value {
    match def.param_type {
        ScriptParamType::Boolean => Value::Bool(is_truthy(raw)),
        ScriptParamType::Number => {
            let trimmed = raw.trim();
            if let Ok(i) = trimmed.parse::<i64>() {
                Value::from(i)
            } else if let Ok(f) = trimmed.parse::<f64>() {
                Value::from(f)
            } else {
                // 校验后不可达；防御性回退保留原始值
                Value::String(raw.to_string())
            }
        }
        _ => Value::String(raw.to_string()),
    }
}

/// env 合并：process < 全局 `scripts.env_json` < 脚本 env < `PARAM_*` 投影（最高）。
/// 覆盖不区分大小写。
pub fn merge_env(
    process_env: HashMap<String, String>,
    global_env: &HashMap<String, String>,
    script_env: &HashMap<String, String>,
    param_envs: &[(String, String)],
) -> HashMap<String, String> {
    let mut env = process_env;
    for layer in [global_env, script_env] {
        // 同层按键排序：只差大小写的两个键也有确定的胜出者，不受 HashMap 遍历顺序影响
        let mut pairs: Vec<(&String, &String)> = layer.iter().collect();
        pairs.sort_by(|a, b| a.0.cmp(b.0));
        for (k, v) in pairs {
            set_env(&mut env, k, v);
        }
    }
    for (k, v) in param_envs {
        set_env(&mut env, k, v);
    }
    env
}

/// cwd 解析：脚本 workspace > 全局默认 > fallback 目录。
pub fn resolve_cwd(
    script_workspace: Option<&str>,
    default_workspace: &str,
    fallback_dir: PathBuf,
) -> PathBuf {
    if let Some(p) = script_workspace.map(str::trim).filter(|s| !s.is_empty()) {
        return PathBuf::from(p);
    }
    let def = default_workspace.trim();
    if !def.is_empty() {
        return PathBuf::from(def);
    }
    fallback_dir
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(key: &str, param_type: ScriptParamType, pass_as: ScriptParamPassAs) -> ScriptParamDef {
        ScriptParamDef {
            key: key.into(),
            label: key.into(),
            param_type,
            required: false,
            default_value: None,
            options: Vec::new(),
            path_mode: None,
            pass_as,
            description: None,
            min: None,
            max: None,
            step: None,
        }
    }

    #[test]
    fn recorded_params_drop_secrets() {
        let schema = vec![
            def("name", ScriptParamType::String, ScriptParamPassAs::Env),
            def("token", ScriptParamType::Secret, ScriptParamPassAs::Env),
        ];
        let effective = HashMap::from([
            ("name".to_string(), "hi".to_string()),
            ("token".to_string(), "s3cr3t".to_string()),
        ]);
        let recorded = recorded_params(&schema, &effective);
        assert_eq!(
            recorded,
            HashMap::from([("name".to_string(), "hi".to_string())])
        );
    }

    #[test]
    fn effective_params_falls_back_to_default() {
        let mut d = def("n", ScriptParamType::Number, ScriptParamPassAs::Env);
        d.default_value = Some("42".into());
        let schema = vec![d, def("s", ScriptParamType::String, ScriptParamPassAs::Env)];

        let out = effective_params(
            &schema,
            &HashMap::from([("s".to_string(), "v".to_string())]),
        );
        assert_eq!(out.get("n").map(String::as_str), Some("42"));
        assert_eq!(out.get("s").map(String::as_str), Some("v"));

        // 显式空串也回退 default（与前端语义一致）
        let out = effective_params(
            &schema,
            &HashMap::from([
                ("n".to_string(), String::new()),
                ("s".to_string(), String::new()),
            ]),
        );
        assert_eq!(out.get("n").map(String::as_str), Some("42"));
        assert_eq!(out.get("s").map(String::as_str), Some(""));

        // 无 default 无值 → 空串
        let schema = vec![def("x", ScriptParamType::String, ScriptParamPassAs::Env)];
        let out = effective_params(&schema, &HashMap::new());
        assert_eq!(out.get("x").map(String::as_str), Some(""));
    }

    #[test]
    fn env_projection_uses_custom_prefix() {
        let schema = vec![def("name", ScriptParamType::String, ScriptParamPassAs::Env)];
        let params = HashMap::from([("name".to_string(), "hi".to_string())]);
        let out = project_params(&schema, &params, "CFG_");
        assert_eq!(out.envs[0], ("CFG_NAME".to_string(), "hi".to_string()));
    }

    #[test]
    fn env_projection_boolean_encoding() {
        let schema = vec![
            def("flag", ScriptParamType::Boolean, ScriptParamPassAs::Env),
            def("name", ScriptParamType::String, ScriptParamPassAs::Env),
        ];
        let params = HashMap::from([
            ("flag".to_string(), "true".to_string()),
            ("name".to_string(), "hi".to_string()),
        ]);
        let out = project_params(&schema, &params, "PARAM_");
        assert_eq!(out.envs[0], ("PARAM_FLAG".to_string(), "1".to_string()));
        assert_eq!(out.envs[1], ("PARAM_NAME".to_string(), "hi".to_string()));
        assert!(out.args.is_empty());
        assert!(out.stdin.is_empty());

        let params = HashMap::from([("flag".to_string(), "false".to_string())]);
        let out = project_params(&schema, &params, "PARAM_");
        assert_eq!(out.envs[0], ("PARAM_FLAG".to_string(), "0".to_string()));
    }

    #[test]
    fn arg_projection_rules() {
        let mut req = def("must", ScriptParamType::String, ScriptParamPassAs::Arg);
        req.required = true;
        let schema = vec![
            req,
            def("flag", ScriptParamType::Boolean, ScriptParamPassAs::Arg),
            def("opt", ScriptParamType::String, ScriptParamPassAs::Arg),
        ];
        let params = HashMap::from([
            ("must".to_string(), "v".to_string()),
            ("flag".to_string(), "true".to_string()),
            ("opt".to_string(), String::new()),
        ]);
        let out = project_params(&schema, &params, "PARAM_");
        assert_eq!(out.args, vec!["--must", "v", "--flag"]);

        // required 空值仍传键（后端校验会拦，投影保持显式）
        let params = HashMap::from([("must".to_string(), String::new())]);
        let out = project_params(&schema, &params, "PARAM_");
        assert_eq!(out.args, vec!["--must", ""]);
        assert!(out.envs.is_empty());
    }

    #[test]
    fn stdin_projection_integer_first_and_exclusion() {
        let schema = vec![
            def("n", ScriptParamType::Number, ScriptParamPassAs::Stdin),
            def("f", ScriptParamType::Number, ScriptParamPassAs::Stdin),
            def("flag", ScriptParamType::Boolean, ScriptParamPassAs::Stdin),
            def("s", ScriptParamType::String, ScriptParamPassAs::Stdin),
        ];
        let params = HashMap::from([
            ("n".to_string(), "10".to_string()),
            ("f".to_string(), "2.5".to_string()),
            ("flag".to_string(), "false".to_string()),
        ]);
        let out = project_params(&schema, &params, "PARAM_");

        // 整数优先：10 而非 10.0
        assert_eq!(out.stdin.get("n"), Some(&serde_json::json!(10)));
        assert!(out.stdin.get("n").unwrap().is_i64());
        assert_eq!(out.stdin.get("f"), Some(&serde_json::json!(2.5)));
        assert_eq!(out.stdin.get("flag"), Some(&serde_json::json!(false)));
        // 空串省略
        assert!(!out.stdin.contains_key("s"));
        // stdin 参数不进 env/argv
        assert!(out.envs.is_empty());
        assert!(out.args.is_empty());
    }

    #[test]
    fn env_merge_priority() {
        let process = HashMap::from([
            ("A".to_string(), "p".to_string()),
            ("B".to_string(), "p".to_string()),
            ("C".to_string(), "p".to_string()),
        ]);
        let global = HashMap::from([("B".to_string(), "g".to_string())]);
        let script = HashMap::from([("C".to_string(), "s".to_string())]);
        let params = vec![("PARAM_X".to_string(), "1".to_string())];
        let env = merge_env(process, &global, &script, &params);
        assert_eq!(env["A"], "p");
        assert_eq!(env["B"], "g");
        assert_eq!(env["C"], "s");
        assert_eq!(env["PARAM_X"], "1");
    }

    #[test]
    fn env_merge_override_ignores_case() {
        // Windows 环境变量名不区分大小写：脚本层的 PATH 必须顶掉继承的 Path，
        // 并存的话 Command 取哪个取决于遍历顺序
        let process = HashMap::from([("Path".to_string(), "system".to_string())]);
        let script = HashMap::from([("PATH".to_string(), "venv".to_string())]);
        let env = merge_env(process, &HashMap::new(), &script, &[]);
        assert_eq!(
            env,
            HashMap::from([("PATH".to_string(), "venv".to_string())])
        );
    }

    #[test]
    fn env_merge_same_layer_case_variants_settle() {
        // 同层只差大小写的两个键：按 key 排序后依次覆盖，结果不随遍历顺序变
        for _ in 0..16 {
            let script = HashMap::from([
                ("PATH".to_string(), "upper".to_string()),
                ("Path".to_string(), "mixed".to_string()),
            ]);
            let env = merge_env(HashMap::new(), &HashMap::new(), &script, &[]);
            assert_eq!(
                env,
                HashMap::from([("Path".to_string(), "mixed".to_string())])
            );
        }
    }

    #[test]
    fn cwd_resolution() {
        assert_eq!(
            resolve_cwd(Some(" W "), "g", PathBuf::from("f")),
            PathBuf::from("W")
        );
        assert_eq!(
            resolve_cwd(None, " g ", PathBuf::from("f")),
            PathBuf::from("g")
        );
        assert_eq!(
            resolve_cwd(None, "", PathBuf::from("f")),
            PathBuf::from("f")
        );
    }
}
