//! Perl 参数模块：`do` 模块文件得到哈希引用，值是原生类型。
//! 字符串值是不解码的 UTF-8 字节串：原样 print 输出的就是 UTF-8，和 Perl 脚本的默认行为一致。

use std::collections::HashMap;

use super::{decimal, value_of, Value};
use crate::domain::ScriptParamDef;

/// 双引号字符串字面量：转义 `\ " $ @`（后两个会触发插值）、`\n \r \t`；控制字符用 `\x{..}`。
fn perl_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '$' => out.push_str("\\$"),
            '@' => out.push_str("\\@"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{{{:x}}}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn float_literal(f: f64) -> String {
    if f.is_nan() {
        "9e999 - 9e999".into()
    } else if f.is_infinite() {
        if f > 0.0 {
            "9e999".to_string()
        } else {
            "-9e999".to_string()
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
            // Perl 没有布尔类型，数字 1 / 0 在条件里就是真 / 假
            Value::Bool(b) => i32::from(b).to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => float_literal(f),
            Value::Text(s) => perl_string(&s),
            Value::Null => "undef".to_string(),
        };
        // 键是标识符，胖箭头左边可以裸写，end 也行
        fields.push_str(&format!("  {} => {literal},\n", def.key));
    }
    format!(
        "# 由 only-mini-tool 运行时生成，勿手改。用法：my $params = do $ENV{{ONLYTOOL_PARAMS}}; 然后使用 $params->{{key}}\n\
         my %params = (\n{fields});\n\\%params\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_hashref() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：my $params = do $ENV{ONLYTOOL_PARAMS}; 然后使用 $params->{key}\n\
             my %params = (\n\
             \x20 name => \"it's \\\"q\\\"\\n中文\",\n\
             \x20 note => \"第一行\\n第二行\",\n\
             \x20 token => \"s3cr3t\",\n\
             \x20 count => 42,\n\
             \x20 ratio => 2.5,\n\
             \x20 debug => 1,\n\
             \x20 choice => undef,\n\
             \x20 input => \"D:/ws/a.txt\",\n\
             \x20 end => \"x\",\n\
             );\n\\%params\n"
        );
    }

    #[test]
    fn empty_schema_and_escaping() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：my $params = do $ENV{ONLYTOOL_PARAMS}; 然后使用 $params->{key}\n\
             my %params = (\n);\n\\%params\n"
        );
        assert_eq!(
            perl_string("a\\b\"c\n$@\u{1}"),
            "\"a\\\\b\\\"c\\n\\$\\@\\x{1}\""
        );
        assert_eq!(float_literal(f64::NAN), "9e999 - 9e999");
        assert_eq!(float_literal(f64::INFINITY), "9e999");
        assert_eq!(float_literal(f64::NEG_INFINITY), "-9e999");
        assert_eq!(float_literal(1e300), "1e300");
    }
}
