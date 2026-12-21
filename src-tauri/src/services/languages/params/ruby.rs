//! Ruby 参数模块：`require_relative` 后得到常量 `PARAMS`（符号键的冻结 Hash，原生类型）。

use std::collections::HashMap;

use super::{decimal, value_of, Value, PARAMS_MODULE_BASE};
use crate::domain::ScriptParamDef;

/// 双引号字符串字面量：转义 `\ " #`（`#{` 与 `#$` 是插值）、`\n \r \t`；
/// 控制字符用 `\u{..}`（带花括号，后面紧挨十六进制字符也不会被读进去）。
fn ruby_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '#' => out.push_str("\\#"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\u{{{:x}}}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn float_literal(f: f64) -> String {
    if f.is_nan() {
        "Float::NAN".into()
    } else if f.is_infinite() {
        if f > 0.0 {
            "Float::INFINITY".to_string()
        } else {
            "-Float::INFINITY".to_string()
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
            Value::Text(s) => ruby_string(&s),
            // 没填的可选项不写，免得 nil 和有值的混在一起
            Value::Null => continue,
        };
        // 符号键里什么名字都能放，end 也行
        fields.push_str(&format!("  {}: {literal},\n", def.key));
    }
    format!(
        "# 由 only-mini-tool 运行时生成，勿手改。用法：require_relative \"{PARAMS_MODULE_BASE}\"；然后使用 PARAMS[:key]\n\
         PARAMS = {{\n{fields}}}.freeze\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_frozen_hash() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：require_relative \"onlytool_params\"；然后使用 PARAMS[:key]\n\
             PARAMS = {\n\
             \x20 name: \"it's \\\"q\\\"\\n中文\",\n\
             \x20 note: \"第一行\\n第二行\",\n\
             \x20 token: \"s3cr3t\",\n\
             \x20 count: 42,\n\
             \x20 ratio: 2.5,\n\
             \x20 debug: true,\n\
             \x20 input: \"D:/ws/a.txt\",\n\
             \x20 end: \"x\",\n\
             }.freeze\n"
        );
    }

    #[test]
    fn empty_schema_and_escaping() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：require_relative \"onlytool_params\"；然后使用 PARAMS[:key]\n\
             PARAMS = {\n}.freeze\n"
        );
        assert_eq!(
            ruby_string("a\\b\"c\n#\u{1}"),
            "\"a\\\\b\\\"c\\n\\#\\u{1}\""
        );
        assert_eq!(float_literal(f64::NAN), "Float::NAN");
        assert_eq!(float_literal(f64::INFINITY), "Float::INFINITY");
        assert_eq!(float_literal(f64::NEG_INFINITY), "-Float::INFINITY");
        assert_eq!(float_literal(1e300), "1e300");
    }
}
