//! PHP 参数模块：`require` 后得到数组 `$params`（原生类型；没填的可选项是 null）。

use std::collections::HashMap;

use super::{decimal, value_of, Value, PARAMS_MODULE_BASE};
use crate::domain::ScriptParamDef;

/// 双引号字符串字面量：转义 `\ " $`（`$` 会触发变量插值，`{$`、`${` 同理）、`\n \r \t`；
/// 控制字符用 `\u{..}`。
fn php_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '$' => out.push_str("\\$"),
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
        "NAN".into()
    } else if f.is_infinite() {
        if f > 0.0 {
            "INF".to_string()
        } else {
            "-INF".to_string()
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
            Value::Text(s) => php_string(&s),
            Value::Null => "null".to_string(),
        };
        // 键是标识符，但 PHP 数组里裸键会被当成常量，统一加引号
        fields.push_str(&format!("  '{}' => {literal},\n", def.key));
    }
    format!(
        "<?php\n\n// 由 only-mini-tool 运行时生成，勿手改。用法：$params = require __DIR__ . '/{PARAMS_MODULE_BASE}.php';\n\nreturn [\n{fields}];\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_array() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "<?php\n\n// 由 only-mini-tool 运行时生成，勿手改。用法：$params = require __DIR__ . '/onlytool_params.php';\n\n\
             return [\n\
             \x20 'name' => \"it's \\\"q\\\"\\n中文\",\n\
             \x20 'note' => \"第一行\\n第二行\",\n\
             \x20 'token' => \"s3cr3t\",\n\
             \x20 'count' => 42,\n\
             \x20 'ratio' => 2.5,\n\
             \x20 'debug' => true,\n\
             \x20 'choice' => null,\n\
             \x20 'input' => \"D:/ws/a.txt\",\n\
             \x20 'end' => \"x\",\n\
             ];\n"
        );
    }

    #[test]
    fn empty_schema_and_escaping() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "<?php\n\n// 由 only-mini-tool 运行时生成，勿手改。用法：$params = require __DIR__ . '/onlytool_params.php';\n\n\
             return [\n];\n"
        );
        assert_eq!(php_string("a\\b\"c\n$\u{1}"), "\"a\\\\b\\\"c\\n\\$\\u{1}\"");
        assert_eq!(float_literal(f64::NAN), "NAN");
        assert_eq!(float_literal(f64::INFINITY), "INF");
        assert_eq!(float_literal(f64::NEG_INFINITY), "-INF");
        assert_eq!(float_literal(1e300), "1e300");
    }
}
