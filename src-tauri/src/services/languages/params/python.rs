//! Python 参数模块：schema → frozen dataclass `Params` + 预填实例 `params`。
//! 脚本同目录运行时 Python 自动加入 `sys.path[0]`，`from onlytool_params import params` 即用。

use std::collections::HashMap;

use crate::domain::{is_truthy, ScriptParamDef, ScriptParamType};

/// Python 关键字（codegen 字段名 + schema 保存校验共用）。
pub fn is_python_keyword(word: &str) -> bool {
    matches!(
        word,
        "False"
            | "None"
            | "True"
            | "and"
            | "as"
            | "assert"
            | "async"
            | "await"
            | "break"
            | "class"
            | "continue"
            | "def"
            | "del"
            | "elif"
            | "else"
            | "except"
            | "finally"
            | "for"
            | "from"
            | "global"
            | "if"
            | "import"
            | "in"
            | "is"
            | "lambda"
            | "nonlocal"
            | "not"
            | "or"
            | "pass"
            | "raise"
            | "return"
            | "try"
            | "while"
            | "with"
            | "yield"
    )
}

/// Python 字符串字面量转义：`\ " \n \r \t` 与控制字符（\xNN）。
fn py_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 参数值的 Python 表达式（按 schema 类型）：
/// string/select/path → 字符串字面量（path 包 `Path(...)`）；
/// number → 整数优先 `int`，否则 `float`，NaN/Inf 特判 `float("nan")` 防 NameError；
/// number / select 留空 → `None`（没填即未提供）；
/// boolean → True/False。
fn py_value_expr(def: &ScriptParamDef, raw: &str) -> String {
    match def.param_type {
        ScriptParamType::Boolean => {
            if is_truthy(raw) {
                "True".into()
            } else {
                "False".into()
            }
        }
        // 字段默认值是 None 的，标注随之写成 Optional（见 py_type_expr）
        ScriptParamType::Number | ScriptParamType::Select if raw.trim().is_empty() => "None".into(),
        ScriptParamType::Number => {
            let trimmed = raw.trim();
            if trimmed.parse::<i64>().is_ok() {
                trimmed.to_string()
            } else if let Ok(f) = trimmed.parse::<f64>() {
                if f.is_nan() {
                    "float(\"nan\")".to_string()
                } else if f.is_infinite() {
                    if f > 0.0 {
                        "float(\"inf\")".to_string()
                    } else {
                        "float(\"-inf\")".to_string()
                    }
                } else {
                    format!("{f}")
                }
            } else {
                // 校验后不可达；防御性回退字符串
                py_escape(raw)
            }
        }
        ScriptParamType::Path => format!("Path({})", py_escape(raw)),
        _ => py_escape(raw),
    }
}

/// dataclass 字段的 Python 类型标注表达式。
/// 可选的 number / select 没有默认值时，留空即 `None`，标注加 `Optional`。
fn py_type_expr(def: &ScriptParamDef) -> String {
    let base = match def.param_type {
        ScriptParamType::String | ScriptParamType::Text | ScriptParamType::Secret => {
            "str".to_string()
        }
        ScriptParamType::Path => "Path".to_string(),
        ScriptParamType::Number => "Union[int, float]".to_string(),
        ScriptParamType::Boolean => "bool".to_string(),
        ScriptParamType::Select => {
            let opts: Vec<String> = def.options.iter().map(|o| py_escape(o)).collect();
            format!("Literal[{}]", opts.join(", "))
        }
    };
    let blank_is_none = !def.required
        && matches!(
            def.param_type,
            ScriptParamType::Number | ScriptParamType::Select
        )
        && def
            .default_value
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty();
    if blank_is_none {
        format!("Optional[{base}]")
    } else {
        base
    }
}

/// 生成参数模块源码：schema → frozen dataclass `Params` + 预填实例 `params`。
pub fn render(schema: &[ScriptParamDef], effective: &HashMap<String, String>) -> String {
    // required 无默认在前、optional 带默认在后（dataclass 字段序约束）
    let mut ordered: Vec<&ScriptParamDef> = schema.iter().collect();
    ordered.sort_by_key(|d| !d.required);

    let mut class_fields = String::new();
    let mut ctor_args = String::new();

    for def in ordered {
        // Python 关键字 key 追加 `_`（保存校验会拒绝新关键字 key，存量防御）
        let field_name = if is_python_keyword(&def.key) {
            format!("{}_", def.key)
        } else {
            def.key.clone()
        };
        let value = effective.get(&def.key).cloned().unwrap_or_default();
        let value_expr = py_value_expr(def, &value);

        if def.required {
            class_fields.push_str(&format!("    {}: {}\n", field_name, py_type_expr(def)));
        } else {
            class_fields.push_str(&format!(
                "    {}: {} = {}\n",
                field_name,
                py_type_expr(def),
                py_value_expr(def, def.default_value.as_deref().unwrap_or(""))
            ));
        }
        ctor_args.push_str(&format!("    {}={},\n", field_name, value_expr));
    }

    // 空 schema 也生成合法模块（空类体需 pass）
    let class_body = if class_fields.is_empty() {
        "    pass".to_string()
    } else {
        class_fields
    };

    format!(
        r#"# 由 only-mini-tool 运行时生成，勿手改（参数 schema → dataclass + 本次运行实例）。
# 用法：from onlytool_params import params
from dataclasses import dataclass
from typing import Literal, Optional, Union
from pathlib import Path


@dataclass(frozen=True)
class Params:
{class_body}

params = Params(
{ctor_args})
"#
    )
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn render_params_module_full_shape() {
        let mut name = def("name", ScriptParamType::String);
        name.required = true;
        let mut limit = def("limit", ScriptParamType::Number);
        limit.default_value = Some("10".into());
        let mut mode = def("mode", ScriptParamType::Select);
        mode.default_value = Some("a".into());
        mode.options = vec!["a".into(), "b".into()];
        let mut debug = def("debug", ScriptParamType::Boolean);
        debug.default_value = Some("false".into());
        let mut input = def("input", ScriptParamType::Path);
        input.default_value = Some("".into());

        let effective = HashMap::from([
            ("name".to_string(), "hi \"q\"\\\n".to_string()),
            ("limit".to_string(), "42".to_string()),
            ("mode".to_string(), "b".to_string()),
            ("debug".to_string(), "true".to_string()),
            ("input".to_string(), "D:/ws/a.txt".to_string()),
        ]);
        let src = render(&[name, limit, mode, debug, input], &effective);

        // required 无默认在前
        let name_pos = src.find("    name: str").unwrap();
        let limit_pos = src.find("    limit: Union[int, float] = 10").unwrap();
        assert!(name_pos < limit_pos, "required field must come first");
        // 类型映射与转义
        assert!(src.contains("    mode: Literal[\"a\", \"b\"] = \"a\""));
        assert!(src.contains("    debug: bool = False"));
        assert!(src.contains("    input: Path = Path(\"\")"));
        // 实例值：转义（\" \\ \n）、int、Literal 值、True、Path 包裹
        assert!(src.contains("    name=\"hi \\\"q\\\"\\\\\\n\","));
        assert!(src.contains("    limit=42,"));
        assert!(src.contains("    mode=\"b\","));
        assert!(src.contains("    debug=True,"));
        assert!(src.contains("    input=Path(\"D:/ws/a.txt\"),"));
        // 头部契约与 frozen
        assert!(src.contains("from onlytool_params import params"));
        assert!(src.contains("@dataclass(frozen=True)"));
        assert!(src.contains("from typing import Literal, Optional, Union"));
    }

    #[test]
    fn text_and_secret_are_str_fields() {
        let schema = [
            def("note", ScriptParamType::Text),
            def("token", ScriptParamType::Secret),
        ];
        let src = render(
            &schema,
            &HashMap::from([
                ("note".to_string(), "a\nb".to_string()),
                ("token".to_string(), "t".to_string()),
            ]),
        );
        assert!(src.contains("    note: str = \"\""));
        assert!(src.contains("    note=\"a\\nb\","));
        assert!(src.contains("    token: str = \"\""));
        assert!(src.contains("    token=\"t\","));
    }

    #[test]
    fn render_params_module_blank_optional_number_and_select_are_none() {
        // 可选的 number / select 没有默认值：留空即未提供，值是 None，标注是 Optional
        let mut mode = def("mode", ScriptParamType::Select);
        mode.options = vec!["a".into(), "b".into()];
        let schema = vec![
            def("count", ScriptParamType::Number),
            mode,
            def("name", ScriptParamType::String),
            def("out", ScriptParamType::Path),
        ];
        let src = render(&schema, &HashMap::new());
        assert!(src.contains("    count: Optional[Union[int, float]] = None"));
        assert!(src.contains("    mode: Optional[Literal[\"a\", \"b\"]] = None"));
        assert!(src.contains("    count=None,"));
        assert!(src.contains("    mode=None,"));
        // string 与 path 不在这次裁定里，保持原样
        assert!(src.contains("    name: str = \"\""));
        assert!(src.contains("    out: Path = Path(\"\")"));

        // 有默认值的可选参数：标注不加 Optional。留空回退默认值发生在 scripts::prepare 的
        // effective_params，模块拿到的是回退后的值
        let mut limit = def("limit", ScriptParamType::Number);
        limit.default_value = Some("10".into());
        let mut kind = def("kind", ScriptParamType::Select);
        kind.options = vec!["x".into(), "y".into()];
        kind.default_value = Some("y".into());
        let schema = vec![limit, kind];
        let effective = HashMap::from([
            ("limit".to_string(), "10".to_string()),
            ("kind".to_string(), "y".to_string()),
        ]);
        let src = render(&schema, &effective);
        assert!(src.contains("    limit: Union[int, float] = 10"));
        assert!(src.contains("    limit=10,"));
        assert!(src.contains("    kind: Literal[\"x\", \"y\"] = \"y\""));
        assert!(src.contains("    kind=\"y\","));

        // 必填的 number 由运行前校验保证非空，标注不加 Optional
        let mut req = def("req", ScriptParamType::Number);
        req.required = true;
        let src = render(
            std::slice::from_ref(&req),
            &HashMap::from([("req".to_string(), "5".to_string())]),
        );
        assert!(src.contains("    req: Union[int, float]\n"));
        assert!(src.contains("    req=5,"));
    }

    #[test]
    fn render_params_module_edge_cases() {
        // 空 schema：空 dataclass（pass）+ 空实例，import 不炸
        let src = render(&[], &HashMap::new());
        assert!(src.contains("class Params:\n    pass\n"));
        assert!(src.contains("params = Params("));
        assert!(src.contains("from typing import Literal, Optional, Union"));

        // number NaN/Inf 特判
        let mut n = def("n", ScriptParamType::Number);
        n.default_value = Some("0".into());
        let src = render(
            &[n.clone()],
            &HashMap::from([("n".to_string(), "nan".to_string())]),
        );
        assert!(src.contains("    n=float(\"nan\"),"));
        let src = render(
            &[n.clone()],
            &HashMap::from([("n".to_string(), "-inf".to_string())]),
        );
        assert!(src.contains("    n=float(\"-inf\"),"));
        // 小数
        let src = render(&[n], &HashMap::from([("n".to_string(), "2.5".to_string())]));
        assert!(src.contains("    n=2.5,"));

        // Python 关键字 key（存量防御）：字段名追加 _
        let kw = def("class", ScriptParamType::String);
        let src = render(
            &[kw],
            &HashMap::from([("class".to_string(), "x".to_string())]),
        );
        assert!(src.contains("    class_: str"));
        assert!(src.contains("    class_=\"x\","));
    }
}
