//! 批处理参数模块：call 之后得到「env 前缀 + key」变量（全部是字符串）。
//! 变量名带前缀：cmd 变量名不分大小写，key 叫 `path` 会冲掉 `PATH`。

use std::collections::HashMap;

use super::{value_of, Value, PARAMS_MODULE_BASE};
use crate::domain::ScriptParamDef;

/// `set "k=v"` 里的值：批处理文件里 `%%` 是字面的 `%`；双引号没法表示，换成单引号；
/// 换行没法表示，换成空格。调用方开了延迟扩展时 `!` 会被吃掉，是已知限制。
fn batch_value(raw: &str) -> String {
    raw.replace('%', "%%")
        .replace('"', "'")
        .replace("\r\n", " ")
        .replace(['\r', '\n'], " ")
}

pub fn render(
    schema: &[ScriptParamDef],
    effective: &HashMap<String, String>,
    env_prefix: &str,
) -> String {
    let mut lines = String::new();
    for def in schema {
        let value = effective.get(&def.key).cloned().unwrap_or_default();
        let text = match value_of(def, &value) {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => format!("{f}"),
            Value::Text(s) => batch_value(&s),
            Value::Null => String::new(),
        };
        lines.push_str(&format!("@set \"{}{}={text}\"\n", env_prefix, def.key));
    }
    let example = schema
        .first()
        .map(|def| format!("{env_prefix}{}", def.key))
        .unwrap_or_else(|| format!("{env_prefix}key"));
    format!(
        "@rem 由 only-mini-tool 运行时生成，勿手改。用法：@call \"%~dp0{PARAMS_MODULE_BASE}.<扩展名>\"（扩展名同脚本）；变量名是 env 前缀加参数 key，如 {example}\n{lines}"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_prefixed_variables() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective, "PARAM_"),
            "@rem 由 only-mini-tool 运行时生成，勿手改。用法：@call \"%~dp0onlytool_params.<扩展名>\"（扩展名同脚本）；变量名是 env 前缀加参数 key，如 PARAM_name\n\
             @set \"PARAM_name=it's 'q' 中文\"\n\
             @set \"PARAM_note=第一行 第二行\"\n\
             @set \"PARAM_token=s3cr3t\"\n\
             @set \"PARAM_count=42\"\n\
             @set \"PARAM_ratio=2.5\"\n\
             @set \"PARAM_debug=true\"\n\
             @set \"PARAM_choice=\"\n\
             @set \"PARAM_input=D:/ws/a.txt\"\n\
             @set \"PARAM_end=x\"\n"
        );
    }

    #[test]
    fn empty_schema_and_escaping() {
        assert_eq!(
            render(&[], &HashMap::new(), "X_"),
            "@rem 由 only-mini-tool 运行时生成，勿手改。用法：@call \"%~dp0onlytool_params.<扩展名>\"（扩展名同脚本）；变量名是 env 前缀加参数 key，如 X_key\n"
        );
        assert_eq!(batch_value("100% \"a\"\r\nb"), "100%% 'a' b");
    }
}
