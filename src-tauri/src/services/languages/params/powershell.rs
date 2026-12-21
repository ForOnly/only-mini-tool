//! PowerShell 参数模块：dot-source 后得到 `$params`（`[pscustomobject]`，原生类型）。

use std::collections::HashMap;

use super::{decimal, value_of, Value, PARAMS_MODULE_BASE};
use crate::domain::ScriptParamDef;

/// 单引号字符串字面量，`'` 写成 `''`；换行原样保留。
fn ps_string(raw: &str) -> String {
    format!("'{}'", raw.replace('\'', "''"))
}

/// PowerShell 没有字面的 NaN / Infinity。
fn float_literal(f: f64) -> String {
    if f.is_nan() {
        "[double]::NaN".into()
    } else if f.is_infinite() {
        if f > 0.0 {
            "[double]::PositiveInfinity".to_string()
        } else {
            "[double]::NegativeInfinity".to_string()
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
            Value::Bool(true) => "$true".to_string(),
            Value::Bool(false) => "$false".to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => float_literal(f),
            Value::Text(s) => ps_string(&s),
            Value::Null => "$null".to_string(),
        };
        fields.push_str(&format!("    {} = {literal}\n", def.key));
    }
    format!(
        "# 由 only-mini-tool 运行时生成，勿手改。用法：. \"$PSScriptRoot\\{PARAMS_MODULE_BASE}.<扩展名>\"（扩展名同脚本），然后使用 $params\n\
         $params = [pscustomobject]@{{\n{fields}}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_typed_object() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：. \"$PSScriptRoot\\onlytool_params.<扩展名>\"（扩展名同脚本），然后使用 $params\n\
             $params = [pscustomobject]@{\n\
             \x20   name = 'it''s \"q\"\n中文'\n\
             \x20   note = '第一行\n第二行'\n\
             \x20   token = 's3cr3t'\n\
             \x20   count = 42\n\
             \x20   ratio = 2.5\n\
             \x20   debug = $true\n\
             \x20   choice = $null\n\
             \x20   input = 'D:/ws/a.txt'\n\
             \x20   end = 'x'\n\
             }\n"
        );
    }

    #[test]
    fn empty_schema_and_special_floats() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：. \"$PSScriptRoot\\onlytool_params.<扩展名>\"（扩展名同脚本），然后使用 $params\n\
             $params = [pscustomobject]@{\n}\n"
        );
        assert_eq!(float_literal(f64::NAN), "[double]::NaN");
        assert_eq!(float_literal(f64::INFINITY), "[double]::PositiveInfinity");
        assert_eq!(
            float_literal(f64::NEG_INFINITY),
            "[double]::NegativeInfinity"
        );
        assert_eq!(float_literal(1e300), "1e300");
        assert_eq!(ps_string("a'b"), "'a''b'");
    }
}
