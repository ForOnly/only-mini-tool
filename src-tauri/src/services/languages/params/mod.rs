//! 参数模块生成器：schema → 本次运行的参数对象源码，按语言定义的 `paramsModule` 分发。
//! 模块文件写在脚本同目录（文件名见 `launch::params_module_file`），换行与 BOM 跟脚本同一套规则。

mod batch;
mod javascript;
mod lua;
mod perl;
mod php;
mod powershell;
mod python;
mod r;
mod ruby;
mod shell;

use std::collections::HashMap;

use crate::domain::{is_truthy, ModuleKind, ScriptParamDef, ScriptParamType};

pub use python::is_python_keyword;

use super::launch::PARAMS_MODULE_BASE;

/// 参数值按类型归一后的形态，各语言生成器只管怎么写出来。
pub(super) enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    /// 可选的 number / select 留空：没填即未提供
    Null,
}

/// 整数优先（`10` 而非 `10.0`，避免 Python 侧 `range(10.0)` 这类报错），小数回退 f64。
pub(super) fn value_of(def: &ScriptParamDef, raw: &str) -> Value {
    match def.param_type {
        ScriptParamType::Boolean => Value::Bool(is_truthy(raw)),
        ScriptParamType::Number => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Value::Null
            } else if let Ok(i) = trimmed.parse::<i64>() {
                Value::Int(i)
            } else if let Ok(f) = trimmed.parse::<f64>() {
                Value::Float(f)
            } else {
                // 校验后不可达；防御性回退原始值
                Value::Text(raw.to_string())
            }
        }
        ScriptParamType::Select if raw.trim().is_empty() => Value::Null,
        _ => Value::Text(raw.to_string()),
    }
}

/// 小数的一般写法：常规量级用普通记数，很大或很小用科学记数（各语言都认），
/// 免得写出几百位的字面量。
pub(super) fn decimal(f: f64) -> String {
    let magnitude = f.abs();
    if magnitude == 0.0 || (1e-4..1e16).contains(&magnitude) {
        format!("{f}")
    } else {
        format!("{f:e}")
    }
}

/// 没有生成器的语言返回 None，不写模块文件。
pub fn render(
    kind: ModuleKind,
    schema: &[ScriptParamDef],
    effective: &HashMap<String, String>,
    env_prefix: &str,
) -> Option<String> {
    match kind {
        ModuleKind::None => None,
        ModuleKind::Python => Some(python::render(schema, effective)),
        ModuleKind::Powershell => Some(powershell::render(schema, effective)),
        ModuleKind::Javascript => Some(javascript::render(schema, effective)),
        ModuleKind::Lua => Some(lua::render(schema, effective)),
        ModuleKind::Shell => Some(shell::render(schema, effective)),
        ModuleKind::Batch => Some(batch::render(schema, effective, env_prefix)),
        ModuleKind::Ruby => Some(ruby::render(schema, effective)),
        ModuleKind::Php => Some(php::render(schema, effective)),
        ModuleKind::Perl => Some(perl::render(schema, effective)),
        ModuleKind::R => Some(r::render(schema, effective)),
    }
}

#[cfg(test)]
pub(super) mod testutil {
    use super::*;

    fn def(key: &str, param_type: ScriptParamType) -> ScriptParamDef {
        ScriptParamDef {
            key: key.into(),
            label: key.into(),
            param_type,
            required: false,
            default_value: None,
            options: Vec::new(),
            path_mode: None,
            pass_as: crate::domain::ScriptParamPassAs::Env,
            description: None,
            min: None,
            max: None,
            step: None,
        }
    }

    /// 各语言生成器共用的样例：带引号、换行、中文的字符串，多行文本，secret，整数、小数、布尔、
    /// 留空的下拉、路径，以及一个恰好是关键字的名字。顺序即 schema 顺序。
    pub fn sample() -> (Vec<ScriptParamDef>, HashMap<String, String>) {
        let mut choice = def("choice", ScriptParamType::Select);
        choice.options = vec!["a".into(), "b".into()];
        let schema = vec![
            def("name", ScriptParamType::String),
            def("note", ScriptParamType::Text),
            def("token", ScriptParamType::Secret),
            def("count", ScriptParamType::Number),
            def("ratio", ScriptParamType::Number),
            def("debug", ScriptParamType::Boolean),
            choice,
            def("input", ScriptParamType::Path),
            def("end", ScriptParamType::String),
        ];
        let effective = HashMap::from([
            ("name".to_string(), "it's \"q\"\n中文".to_string()),
            ("note".to_string(), "第一行\n第二行".to_string()),
            ("token".to_string(), "s3cr3t".to_string()),
            ("count".to_string(), "42".to_string()),
            ("ratio".to_string(), "2.5".to_string()),
            ("debug".to_string(), "true".to_string()),
            ("input".to_string(), "D:/ws/a.txt".to_string()),
            ("end".to_string(), "x".to_string()),
        ]);
        (schema, effective)
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::sample;
    use super::*;

    #[test]
    fn values_follow_param_types() {
        let (schema, effective) = sample();
        let value = |key: &str| {
            let def = schema.iter().find(|d| d.key == key).expect("key");
            value_of(def, effective.get(key).map(String::as_str).unwrap_or(""))
        };
        assert!(matches!(value("name"), Value::Text(s) if s == "it's \"q\"\n中文"));
        // text 与 secret 在各语言里都是字符串
        assert!(matches!(value("note"), Value::Text(s) if s == "第一行\n第二行"));
        assert!(matches!(value("token"), Value::Text(s) if s == "s3cr3t"));
        assert!(matches!(value("count"), Value::Int(42)));
        assert!(matches!(value("ratio"), Value::Float(f) if f == 2.5));
        assert!(matches!(value("debug"), Value::Bool(true)));
        assert!(matches!(value("choice"), Value::Null));
        assert!(matches!(value("input"), Value::Text(s) if s == "D:/ws/a.txt"));
    }

    #[test]
    fn decimal_switches_to_scientific_notation_at_the_extremes() {
        assert_eq!(decimal(2.5), "2.5");
        assert_eq!(decimal(-42.0), "-42");
        assert_eq!(decimal(0.0), "0");
        assert_eq!(decimal(1e300), "1e300");
        assert_eq!(decimal(1.5e-7), "1.5e-7");
    }

    #[test]
    fn every_kind_but_none_renders_something() {
        let (schema, effective) = sample();
        assert!(render(ModuleKind::None, &schema, &effective, "PARAM_").is_none());
        for kind in [
            ModuleKind::Python,
            ModuleKind::Powershell,
            ModuleKind::Javascript,
            ModuleKind::Lua,
            ModuleKind::Shell,
            ModuleKind::Batch,
            ModuleKind::Ruby,
            ModuleKind::Php,
            ModuleKind::Perl,
            ModuleKind::R,
        ] {
            let src = render(kind, &schema, &effective, "PARAM_").expect("renders");
            assert!(!src.is_empty(), "{kind:?}");
        }
    }
}
