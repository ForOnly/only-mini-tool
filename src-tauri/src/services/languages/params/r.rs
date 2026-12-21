//! R 参数模块：`source` 后得到列表 `params`（原生类型；没填的可选项是 NULL）。

use std::collections::HashMap;

use super::{decimal, value_of, Value};
use crate::domain::ScriptParamDef;

/// 双引号字符串字面量：转义 `\ " \n \r \t`；控制字符用三位八进制 `\nnn`
/// （位数固定，后面紧挨数字也不会被读进去）。
fn r_string(raw: &str) -> String {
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
                out.push_str(&format!("\\{:03o}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn float_literal(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.is_infinite() {
        if f > 0.0 {
            "Inf".to_string()
        } else {
            "-Inf".to_string()
        }
    } else {
        decimal(f)
    }
}

pub fn render(schema: &[ScriptParamDef], effective: &HashMap<String, String>) -> String {
    // 逗号放在字段之间：R 的 list() 末尾留逗号是「空参数」，直接报错
    let mut fields = String::new();
    for (index, def) in schema.iter().enumerate() {
        let value = effective.get(&def.key).cloned().unwrap_or_default();
        let literal = match value_of(def, &value) {
            Value::Bool(b) => if b { "TRUE" } else { "FALSE" }.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => float_literal(f),
            Value::Text(s) => r_string(&s),
            Value::Null => "NULL".to_string(),
        };
        if index > 0 {
            fields.push_str(",\n");
        }
        // 名字统一加引号：if、function 这类保留字也能当名字
        fields.push_str(&format!("  \"{}\" = {literal}", def.key));
    }
    if !schema.is_empty() {
        fields.push('\n');
    }
    format!(
        "# 由 only-mini-tool 运行时生成，勿手改。用法：source(Sys.getenv(\"ONLYTOOL_PARAMS\"))；然后使用 params$key\n\
         params <- list(\n{fields})\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_list() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：source(Sys.getenv(\"ONLYTOOL_PARAMS\"))；然后使用 params$key\n\
             params <- list(\n\
             \x20 \"name\" = \"it's \\\"q\\\"\\n中文\",\n\
             \x20 \"note\" = \"第一行\\n第二行\",\n\
             \x20 \"token\" = \"s3cr3t\",\n\
             \x20 \"count\" = 42,\n\
             \x20 \"ratio\" = 2.5,\n\
             \x20 \"debug\" = TRUE,\n\
             \x20 \"choice\" = NULL,\n\
             \x20 \"input\" = \"D:/ws/a.txt\",\n\
             \x20 \"end\" = \"x\"\n\
             )\n"
        );
    }

    #[test]
    fn empty_schema_and_escaping() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：source(Sys.getenv(\"ONLYTOOL_PARAMS\"))；然后使用 params$key\n\
             params <- list(\n)\n"
        );
        assert_eq!(
            r_string("a\\b\"c\n\u{1}\u{7f}"),
            "\"a\\\\b\\\"c\\n\\001\\177\""
        );
        assert_eq!(float_literal(f64::NAN), "NaN");
        assert_eq!(float_literal(f64::INFINITY), "Inf");
        assert_eq!(float_literal(f64::NEG_INFINITY), "-Inf");
        assert_eq!(float_literal(1e300), "1e300");
    }
}
