//! JavaScript 参数模块：`require` 后得到 `params`（原生类型；CommonJS）。

use std::collections::HashMap;

use super::{value_of, Value, PARAMS_MODULE_BASE};
use crate::domain::ScriptParamDef;

/// JSON 的数字、字符串字面量在 JS 里同样合法；NaN / Infinity 不是 JSON，单独写。
fn float_literal(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.is_infinite() {
        if f > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else {
        serde_json::to_string(&f).unwrap_or_else(|_| "0".into())
    }
}

fn text_literal(s: &str) -> String {
    serde_json::to_string(s).expect("string always serializes to JSON")
}

pub fn render(schema: &[ScriptParamDef], effective: &HashMap<String, String>) -> String {
    let mut lines = Vec::with_capacity(schema.len());
    for def in schema {
        let value = effective.get(&def.key).cloned().unwrap_or_default();
        let literal = match value_of(def, &value) {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => float_literal(f),
            Value::Text(s) => text_literal(&s),
            Value::Null => "null".to_string(),
        };
        // key 是合法标识符，保留字也能直接当属性名（params.class）
        lines.push(format!("  {}: {literal},", def.key));
    }
    format!(
        "// 由 only-mini-tool 运行时生成，勿手改。用法：const params = require(\"./{PARAMS_MODULE_BASE}\")\n\
         module.exports = {{\n{}\n}};\n",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_object() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "// 由 only-mini-tool 运行时生成，勿手改。用法：const params = require(\"./onlytool_params\")\n\
             module.exports = {\n\
             \x20 name: \"it's \\\"q\\\"\\n中文\",\n\
             \x20 note: \"第一行\\n第二行\",\n\
             \x20 token: \"s3cr3t\",\n\
             \x20 count: 42,\n\
             \x20 ratio: 2.5,\n\
             \x20 debug: true,\n\
             \x20 choice: null,\n\
             \x20 input: \"D:/ws/a.txt\",\n\
             \x20 end: \"x\",\n\
             };\n"
        );
    }

    #[test]
    fn empty_schema_and_special_floats() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "// 由 only-mini-tool 运行时生成，勿手改。用法：const params = require(\"./onlytool_params\")\n\
             module.exports = {\n\n};\n"
        );
        assert_eq!(float_literal(f64::NAN), "NaN");
        assert_eq!(float_literal(f64::INFINITY), "Infinity");
        assert_eq!(float_literal(f64::NEG_INFINITY), "-Infinity");
        assert_eq!(float_literal(1e300), "1e+300");
        assert_eq!(text_literal("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
