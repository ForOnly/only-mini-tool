//! Lua 参数模块：`require` 后得到 `params`（原生类型的 table）。
//! `require` 的搜索路径由语言定义的 `LUA_PATH` 默认值指向脚本目录。

use std::collections::HashMap;

use super::{decimal, value_of, Value, PARAMS_MODULE_BASE};
use crate::domain::ScriptParamDef;

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// 双引号字符串字面量：转义 `\ " \n \r \t` 与控制字符（固定三位 `\ddd`，免得后接数字被读成同一段）。
fn lua_string(raw: &str) -> String {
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
                out.push_str(&format!("\\{:03}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn float_literal(f: f64) -> String {
    if f.is_nan() {
        "0/0".into()
    } else if f.is_infinite() {
        if f > 0.0 {
            "math.huge".to_string()
        } else {
            "-math.huge".to_string()
        }
    } else {
        decimal(f)
    }
}

pub fn render(schema: &[ScriptParamDef], effective: &HashMap<String, String>) -> String {
    let mut fields = String::new();
    for def in schema {
        let value = effective.get(&def.key).cloned().unwrap_or_default();
        let literal = match value_of(def, &value) {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => float_literal(f),
            Value::Text(s) => lua_string(&s),
            // nil 字段写了也等于没写，省掉
            Value::Null => continue,
        };
        if KEYWORDS.contains(&def.key.as_str()) {
            fields.push_str(&format!("    [\"{}\"] = {literal},\n", def.key));
        } else {
            fields.push_str(&format!("    {} = {literal},\n", def.key));
        }
    }
    format!(
        "-- 由 only-mini-tool 运行时生成，勿手改。用法：local params = require(\"{PARAMS_MODULE_BASE}\")\n\
         return {{\n{fields}}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_table_with_bracketed_keyword_keys() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "-- 由 only-mini-tool 运行时生成，勿手改。用法：local params = require(\"onlytool_params\")\n\
             return {\n\
             \x20   name = \"it's \\\"q\\\"\\n中文\",\n\
             \x20   note = \"第一行\\n第二行\",\n\
             \x20   token = \"s3cr3t\",\n\
             \x20   count = 42,\n\
             \x20   ratio = 2.5,\n\
             \x20   debug = true,\n\
             \x20   input = \"D:/ws/a.txt\",\n\
             \x20   [\"end\"] = \"x\",\n\
             }\n"
        );
    }

    #[test]
    fn empty_schema_and_escaping() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "-- 由 only-mini-tool 运行时生成，勿手改。用法：local params = require(\"onlytool_params\")\n\
             return {\n}\n"
        );
        assert_eq!(
            lua_string("a\\b\"c\nd\te\u{1}"),
            "\"a\\\\b\\\"c\\nd\\te\\001\""
        );
        assert_eq!(float_literal(f64::NAN), "0/0");
        assert_eq!(float_literal(f64::INFINITY), "math.huge");
        assert_eq!(float_literal(f64::NEG_INFINITY), "-math.huge");
        assert_eq!(float_literal(1e300), "1e300");
    }
}
