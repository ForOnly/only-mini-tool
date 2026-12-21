//! 语言定义（ts-rs 导出）。语言是数据：运行路径只读定义，不按语言分支。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 临时文件换行。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LineEndings {
    /// 保持正文原样
    Preserve,
    Lf,
    Crlf,
}

/// 启动方式。`Argv`：程序、前缀参数、脚本、参数逐个传；
/// `CommandLine`：脚本与参数拼成一段带引号的命令行，整段作为一个原样参数跟在前缀参数后面（`cmd /s /c`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LaunchStyle {
    Argv,
    CommandLine,
}

/// 参数模块生成器：脚本里一行引入，拿到本次运行的参数对象。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ModuleKind {
    None,
    Python,
    Powershell,
    Javascript,
    Lua,
    /// Bash 关联数组 `params`
    Shell,
    /// 批处理变量，变量名带 env 前缀
    Batch,
    /// Ruby 常量 `PARAMS`（符号键的冻结 Hash）
    Ruby,
    /// PHP 数组，`require` 模块文件得到
    Php,
    /// Perl 哈希引用，`do` 模块文件得到
    Perl,
    /// R 列表 `params`，`source` 模块文件得到
    R,
}

/// 后端格式化能力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FormatterKind {
    None,
    Black,
}

/// 一条语言定义。既是 `languages` 表的行，也是新增、修改语言时的载荷；
/// `builtIn` 由后端维护，写入时忽略。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct LanguageDef {
    /// 稳定标识，建后不可改
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub built_in: bool,
    pub extension: String,
    pub line_endings: LineEndings,
    #[serde(default)]
    pub bom: bool,
    /// 每次运行写在脚本最前面的行
    #[serde(default)]
    pub prelude: String,
    pub launch: LaunchStyle,
    /// 新建运行时时的建议值
    #[serde(default)]
    pub default_program: String,
    /// 新建运行时时的建议前缀参数：一行文字，写法同运行时的前缀参数（见 `split_args`）
    #[serde(default)]
    pub default_args: String,
    /// 未显式设置时才注入的环境变量；值里可用 `{scriptDir}`
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub params_module: ModuleKind,
    pub formatter: FormatterKind,
    /// 「测试」用的探测脚本正文
    #[serde(default)]
    pub probe: String,
    /// 编辑器高亮用的 Monaco 语言 id，空为纯文本
    #[serde(default)]
    pub editor_language: String,
}

/// 语言定义文件（JSON）：一种语言的定义单独导入导出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct LanguagePackage {
    pub format: String,
    pub version: u32,
    pub definition: LanguageDef,
}

/// env 键值对的简写。
fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

/// 内置语言。只在迁移 006 写入和「恢复内置」时用到，运行时以库里的行为准。
pub fn built_in_languages() -> Vec<LanguageDef> {
    vec![
        LanguageDef {
            id: "python".into(),
            label: "Python".into(),
            built_in: true,
            extension: "py".into(),
            line_endings: LineEndings::Preserve,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "python".into(),
            default_args: String::new(),
            // stdio 与工具统一 UTF-8；stdout 接管道时 Python 是块缓冲，不关缓冲要等进程结束才看得到输出
            env: env(&[("PYTHONIOENCODING", "utf-8"), ("PYTHONUNBUFFERED", "1")]),
            params_module: ModuleKind::Python,
            formatter: FormatterKind::Black,
            probe: "import sys; print(sys.version.split()[0])".into(),
            editor_language: "python".into(),
        },
        LanguageDef {
            id: "powershell".into(),
            label: "PowerShell".into(),
            built_in: true,
            extension: "ps1".into(),
            line_endings: LineEndings::Preserve,
            // Windows PowerShell 5.1 读不带 BOM 的脚本按系统代码页解析，中文会乱码甚至解析失败
            bom: true,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "powershell.exe".into(),
            default_args: "-NoProfile -File".into(),
            env: BTreeMap::new(),
            params_module: ModuleKind::Powershell,
            formatter: FormatterKind::None,
            probe: r#"$PSVersionTable.PSVersion.ToString()"#.into(),
            editor_language: "powershell".into(),
        },
        LanguageDef {
            id: "batch".into(),
            label: "Batch".into(),
            built_in: true,
            extension: "cmd".into(),
            // 只认 LF 的批处理文件里 goto、call 找不到标签
            line_endings: LineEndings::Crlf,
            bom: false,
            // cmd 按控制台代码页读批处理；先切到 UTF-8，后面的中文才按 UTF-8 解析
            prelude: "@chcp 65001>nul".into(),
            launch: LaunchStyle::CommandLine,
            default_program: "cmd.exe".into(),
            default_args: "/d /s /c".into(),
            env: BTreeMap::new(),
            params_module: ModuleKind::Batch,
            formatter: FormatterKind::None,
            probe: "ver".into(),
            editor_language: "bat".into(),
        },
        LanguageDef {
            id: "bash".into(),
            label: "Bash".into(),
            built_in: true,
            extension: "sh".into(),
            // CRLF 会让 bash 把 \r 当成命令的一部分
            line_endings: LineEndings::Lf,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "bash".into(),
            default_args: String::new(),
            env: BTreeMap::new(),
            params_module: ModuleKind::Shell,
            formatter: FormatterKind::None,
            probe: r#"echo "$BASH_VERSION""#.into(),
            editor_language: "shell".into(),
        },
        LanguageDef {
            id: "javascript".into(),
            label: "JavaScript".into(),
            built_in: true,
            extension: "js".into(),
            line_endings: LineEndings::Preserve,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "node".into(),
            default_args: String::new(),
            env: BTreeMap::new(),
            params_module: ModuleKind::Javascript,
            formatter: FormatterKind::None,
            probe: "console.log(process.version)".into(),
            editor_language: "javascript".into(),
        },
        LanguageDef {
            id: "lua".into(),
            label: "Lua".into(),
            built_in: true,
            extension: "lua".into(),
            line_endings: LineEndings::Preserve,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "lua".into(),
            default_args: String::new(),
            // require 的默认搜索路径按工作目录解析，脚本在临时目录里，要把脚本目录加进去
            env: env(&[("LUA_PATH", "{scriptDir}/?.lua;;")]),
            params_module: ModuleKind::Lua,
            formatter: FormatterKind::None,
            probe: "print(_VERSION)".into(),
            editor_language: "lua".into(),
        },
        LanguageDef {
            id: "ruby".into(),
            label: "Ruby".into(),
            built_in: true,
            extension: "rb".into(),
            line_endings: LineEndings::Preserve,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "ruby".into(),
            default_args: String::new(),
            // stdio 与工具统一 UTF-8（-E 同时设外部与内部编码）
            env: env(&[("RUBYOPT", "-Eutf-8")]),
            params_module: ModuleKind::Ruby,
            formatter: FormatterKind::None,
            probe: "puts RUBY_VERSION".into(),
            editor_language: "ruby".into(),
        },
        LanguageDef {
            id: "php".into(),
            label: "PHP".into(),
            built_in: true,
            extension: "php".into(),
            line_endings: LineEndings::Preserve,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "php".into(),
            default_args: String::new(),
            env: BTreeMap::new(),
            params_module: ModuleKind::Php,
            formatter: FormatterKind::None,
            probe: "echo PHP_VERSION;".into(),
            editor_language: "php".into(),
        },
        LanguageDef {
            id: "perl".into(),
            label: "Perl".into(),
            built_in: true,
            extension: "pl".into(),
            line_endings: LineEndings::Preserve,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "perl".into(),
            default_args: String::new(),
            // 参数模块的路径经环境变量给脚本，用法一行就够
            env: env(&[("ONLYTOOL_PARAMS", "{scriptDir}/onlytool_params.pl")]),
            params_module: ModuleKind::Perl,
            formatter: FormatterKind::None,
            probe: r#"printf("%vd\n", $^V);"#.into(),
            editor_language: String::new(),
        },
        LanguageDef {
            id: "r".into(),
            label: "R".into(),
            built_in: true,
            extension: "R".into(),
            line_endings: LineEndings::Preserve,
            bom: false,
            prelude: String::new(),
            launch: LaunchStyle::Argv,
            default_program: "Rscript".into(),
            default_args: String::new(),
            // Rscript 下脚本拿不到自己的文件路径，模块文件的路径经环境变量给脚本
            env: env(&[("ONLYTOOL_PARAMS", "{scriptDir}/onlytool_params.R")]),
            params_module: ModuleKind::R,
            formatter: FormatterKind::None,
            probe: r#"cat(paste(R.version$major, R.version$minor, sep = "."))"#.into(),
            editor_language: "r".into(),
        },
    ]
}
