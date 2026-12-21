//! 运行时 DTO（ts-rs 导出）：某种语言用的具体程序与固定前缀参数。

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::errors::AppError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct RuntimeDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub language_id: String,
    pub program: String,
    pub args: Vec<String>,
    pub is_default: bool,
    pub created_at: String,
    /// 最近一次「测试」或真实运行的时间（UTC 的 `YYYY-MM-DD HH:MM:SS`）；没跑过为空
    #[ts(optional)]
    pub last_check_at: Option<String>,
    #[ts(optional)]
    pub last_check_ok: Option<bool>,
    /// 不可用时的原因；可用时是「测试」得到的版本文字
    #[ts(optional)]
    pub last_check_detail: Option<String>,
}

/// 「检测已安装的程序」找到的一个可执行文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct DetectedProgram {
    pub language_id: String,
    /// 可执行文件的完整路径
    pub program: String,
    /// 用语言的探测脚本跑出来的版本文字；没通过为空
    pub version: String,
    /// 探测没通过时的原因；通过为空
    pub error: Option<String>,
    /// 已经用着这个程序的运行时；有就不用再登记
    #[ts(type = "number", optional)]
    pub runtime_id: Option<i64>,
}

/// 登记检测到的程序。名称、前缀参数与是否设为默认由后端定。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct DetectedSave {
    pub language_id: String,
    pub program: String,
    pub version: String,
}

/// 程序路径的比对键：不分大小写、不分斜杠方向（设置里存的和从 PATH 上找到的写法常常不同）。
pub fn program_key(program: &str) -> String {
    let normalized = if cfg!(windows) {
        program.replace('/', "\\")
    } else {
        program.to_string()
    };
    normalized.to_lowercase()
}

/// 已登记的运行时与检测到的可执行文件是不是同一个程序：路径相同，或者运行时存的是裸名字
/// （不带目录），与可执行文件的文件名对得上——裸名字按 PATH 解析，检测找到的也是 PATH 上
/// 的第一个。Windows 上裸名字省略的 `.exe` 补上再比。
pub fn same_program(runtime_program: &str, candidate: &str) -> bool {
    if program_key(runtime_program) == program_key(candidate) {
        return true;
    }
    let bare = Path::new(runtime_program);
    if !bare.parent().is_some_and(|dir| dir.as_os_str().is_empty()) {
        return false;
    }
    let Some(name) = bare.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return false;
    };
    let name = if cfg!(windows) && !name.contains('.') {
        format!("{name}.exe")
    } else {
        name
    };
    let file = Path::new(candidate)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    name.eq_ignore_ascii_case(&file)
}

/// 新增、修改运行时的载荷。`args` 是用户输入的一行文字，保存时拆成数组。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct RuntimeSave {
    pub name: String,
    /// 建后不可改
    pub language_id: String,
    pub program: String,
    /// 固定前缀参数，一行文字；保存时经 `split_args` 拆成数组
    pub args: String,
    pub is_default: bool,
}

/// 把一行前缀参数拆成数组：按空白切分，双引号可以包住带空格的参数（引号本身去掉）。
/// 只认双引号，不处理反斜杠转义——这是给人填的一行文字，不是 shell 语法。
/// 单独一对空引号是一个空参数，紧挨着别的字符时只起拼接作用；引号没闭合报
/// `scripts.runtime_args_invalid`。
pub fn split_args(raw: &str) -> Result<Vec<String>, AppError> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    // 当前参数是否已经开始（空引号 `""` 也算开始）
    let mut started = false;
    for c in raw.chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                started = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if in_quotes {
        return Err(AppError::coded("scripts.runtime_args_invalid", raw.trim()));
    }
    if started {
        args.push(current);
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_line_splits_on_whitespace_and_honors_double_quotes() {
        assert_eq!(split_args("").unwrap(), Vec::<String>::new());
        assert_eq!(
            split_args("  -NoProfile   -File ").unwrap(),
            vec!["-NoProfile", "-File"]
        );
        assert_eq!(
            split_args(r#"-x "a b" ""c"#).unwrap(),
            vec!["-x", "a b", "c"]
        );
        // 单独一对空引号是一个空参数；紧挨着别的字符时只起拼接作用
        assert_eq!(split_args(r#"a "" b"#).unwrap(), vec!["a", "", "b"]);
        assert_eq!(split_args(r#" "--flag""#).unwrap(), vec!["--flag"]);
    }

    #[test]
    fn unterminated_quote_is_a_coded_error() {
        let err = split_args(r#"-x "a b"#).expect_err("unterminated quote");
        assert!(
            matches!(&err, AppError::Coded { code: "scripts.runtime_args_invalid", message } if message == "-x \"a b"),
            "got: {err:?}"
        );
    }

    #[test]
    fn same_program_matches_bare_names_and_path_spellings() {
        assert!(same_program("python", r"D:\Python312\python.exe"));
        assert!(same_program("cmd.exe", r"C:\Windows\System32\cmd.exe"));
        assert!(same_program(
            "C:/Ruby/bin/ruby.exe",
            r"c:\ruby\bin\RUBY.exe"
        ));
        assert!(same_program(
            r"C:\Ruby\bin\ruby.exe",
            r"C:\Ruby\bin\ruby.exe"
        ));

        // 带目录的不算裸名字；名字对不上也不行
        assert!(!same_program(r".\python", r"D:\Python312\python.exe"));
        assert!(!same_program("python3", r"D:\Python312\python.exe"));
        assert!(!same_program(
            r"C:\venv\Scripts\python.exe",
            r"D:\Python312\python.exe"
        ));
    }
}
