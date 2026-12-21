//! Bash 参数模块：source 后得到关联数组 `params`（全部是字符串）。
//! 用关联数组而不是同名变量：key 叫 `UID`、`IFS` 时同名变量只读，source 会直接报错中断。

use std::collections::HashMap;

use super::{value_of, Value, PARAMS_MODULE_BASE};
use crate::domain::ScriptParamDef;

/// 单引号字符串；`'` 写成 `'\''`。
fn sh_quote(raw: &str) -> String {
    format!("'{}'", raw.replace('\'', "'\\''"))
}

pub fn render(schema: &[ScriptParamDef], effective: &HashMap<String, String>) -> String {
    let mut items = String::new();
    for def in schema {
        let value = effective.get(&def.key).cloned().unwrap_or_default();
        let text = match value_of(def, &value) {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => format!("{f}"),
            Value::Text(s) => s,
            Value::Null => String::new(),
        };
        items.push_str(&format!("  [{}]={} \\\n", def.key, sh_quote(&text)));
    }
    format!(
        "# 由 only-mini-tool 运行时生成，勿手改。用法：source \"$(dirname \"$0\")/{PARAMS_MODULE_BASE}.<扩展名>\"（扩展名同脚本），然后使用 ${{params[key]}}\n\
         declare -A params=(\n{items})\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::testutil::sample;
    use super::*;

    #[test]
    fn sample_renders_associative_array() {
        let (schema, effective) = sample();
        assert_eq!(
            render(&schema, &effective),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：source \"$(dirname \"$0\")/onlytool_params.<扩展名>\"（扩展名同脚本），然后使用 ${params[key]}\n\
             declare -A params=(\n\
             \x20 [name]='it'\\''s \"q\"\n中文' \\\n\
             \x20 [note]='第一行\n第二行' \\\n\
             \x20 [token]='s3cr3t' \\\n\
             \x20 [count]='42' \\\n\
             \x20 [ratio]='2.5' \\\n\
             \x20 [debug]='true' \\\n\
             \x20 [choice]='' \\\n\
             \x20 [input]='D:/ws/a.txt' \\\n\
             \x20 [end]='x' \\\n\
             )\n"
        );
    }

    #[test]
    fn empty_schema_and_quoting() {
        assert_eq!(
            render(&[], &HashMap::new()),
            "# 由 only-mini-tool 运行时生成，勿手改。用法：source \"$(dirname \"$0\")/onlytool_params.<扩展名>\"（扩展名同脚本），然后使用 ${params[key]}\n\
             declare -A params=(\n)\n"
        );
        assert_eq!(sh_quote("a'b"), "'a'\\''b'");
    }
}
