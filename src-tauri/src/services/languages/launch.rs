//! 按语言定义落临时脚本、拼启动命令。运行与探测共用；这里没有按语言的分支，只读定义。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::domain::{LanguageDef, LaunchStyle, LineEndings};
use crate::errors::AppError;
use crate::infrastructure::process::default_env;

/// 参数模块文件的主名，扩展名跟语言；应用专属前缀防与用户脚本的模块重名。
pub const PARAMS_MODULE_BASE: &str = "onlytool_params";

/// 启动计划：`raw_arg` 有值时原样接在 `args` 后面，不走 argv 转义；开头的空格是它自带的
/// 分隔，追加的一方不再补。
#[derive(Debug, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    pub raw_arg: Option<String>,
}

/// 临时脚本文件名：`run-<uuid>.<扩展名>`；探测用 `probe` 前缀，和运行用的文件区分开。
pub fn temp_file_name(def: &LanguageDef, prefix: &str) -> String {
    format!("{prefix}-{}.{}", Uuid::new_v4(), def.extension)
}

pub fn params_module_file(def: &LanguageDef) -> String {
    format!("{PARAMS_MODULE_BASE}.{}", def.extension)
}

/// 正文 → 落盘字节：前置行 + 正文，按定义统一换行、加 BOM。
pub fn materialize(def: &LanguageDef, body: &str) -> Vec<u8> {
    let mut text = String::new();
    let prelude = def.prelude.trim_end();
    if !prelude.is_empty() {
        text.push_str(prelude);
        text.push('\n');
    }
    text.push_str(body);
    match def.line_endings {
        LineEndings::Preserve => {}
        LineEndings::Lf => text = text.replace("\r\n", "\n"),
        // 末尾补一个换行：cmd 读不以换行结尾的批处理时最后一行行为不稳定
        LineEndings::Crlf => {
            if !text.ends_with('\n') {
                text.push('\n');
            }
            text = text.replace("\r\n", "\n").replace('\n', "\r\n");
        }
    }
    let mut bytes = Vec::with_capacity(text.len() + 3);
    if def.bom {
        bytes.extend_from_slice("\u{feff}".as_bytes());
    }
    bytes.extend_from_slice(text.as_bytes());
    bytes
}

pub fn build_plan(
    def: &LanguageDef,
    program: &str,
    prefix_args: &[String],
    script_path: &Path,
    dyn_args: &[String],
) -> LaunchPlan {
    match def.launch {
        LaunchStyle::Argv => {
            let mut args = Vec::with_capacity(prefix_args.len() + dyn_args.len() + 1);
            args.extend_from_slice(prefix_args);
            args.push(script_path.to_string_lossy().into_owned());
            args.extend_from_slice(dyn_args);
            LaunchPlan {
                program: program.to_string(),
                args,
                raw_arg: None,
            }
        }
        // 外层一对引号给 cmd /s /c 剥掉，里面才是完整的命令行；不多包这一层，
        // 脚本路径带空格时会在空格处被截断
        LaunchStyle::CommandLine => LaunchPlan {
            program: program.to_string(),
            args: prefix_args.to_vec(),
            raw_arg: Some(format!(
                " \"{}\"",
                command_line(&script_path.to_string_lossy(), dyn_args)
            )),
        },
    }
}

/// 等效命令回显：程序 + 前缀参数 + 「脚本名.扩展名」+ 动态参数。用脚本名而不是随机临时路径，
/// 保可读；含空白或空串的片段加引号，仅供展示，不保证可直接粘贴执行。
pub fn display_command(
    def: &LanguageDef,
    program: &str,
    prefix_args: &[String],
    script_name: &str,
    dyn_args: &[String],
) -> String {
    let mut parts: Vec<String> = vec![quote_if_needed(program)];
    parts.extend(prefix_args.iter().map(|s| quote_if_needed(s)));
    let script = format!("{script_name}.{}", def.extension);
    match def.launch {
        LaunchStyle::Argv => {
            parts.push(quote_if_needed(&script));
            parts.extend(dyn_args.iter().map(|s| quote_if_needed(s)));
        }
        LaunchStyle::CommandLine => parts.push(format!("\"{}\"", command_line(&script, dyn_args))),
    }
    parts.join(" ")
}

/// 命令行模式下引号里的那一段：带引号的脚本 + 参数。
fn command_line(script: &str, dyn_args: &[String]) -> String {
    let mut line = format!("\"{script}\"");
    for arg in dyn_args {
        line.push(' ');
        line.push_str(&cmd_quote(arg));
    }
    line
}

/// cmd 命令行里的参数引号：空或含空白才加引号。`& | < > ^ %` 与内嵌双引号加引号也挡不住，
/// 是已知限制（这类值走参数模块或 env 通道）。
fn cmd_quote(arg: &str) -> String {
    if arg.is_empty() || arg.chars().any(char::is_whitespace) {
        format!("\"{arg}\"")
    } else {
        arg.to_string()
    }
}

fn quote_if_needed(s: &str) -> String {
    if s.is_empty() {
        "\"\"".to_string()
    } else if s.contains(char::is_whitespace) {
        format!("\"{s}\"")
    } else {
        s.to_string()
    }
}

/// 补语言定义的 env 默认值：未显式设置才注入；值里的 `{scriptDir}` 换成脚本所在目录。
pub fn apply_env_defaults(def: &LanguageDef, env: &mut HashMap<String, String>, script_dir: &Path) {
    for (key, value) in &def.env {
        default_env(
            env,
            key,
            &value.replace("{scriptDir}", &script_dir.to_string_lossy()),
        );
    }
}

/// 临时文件守卫：脚本（可带同目录的参数模块）落盘，Drop 时一并删除。
/// 正常路径随守卫 drop 删除；app 崩溃残留由启动时的清理兜底。
pub struct TempFiles {
    paths: Vec<PathBuf>,
}

impl TempFiles {
    /// `file_name` 含扩展名；`module_src` 有值时在同目录再写参数模块。
    pub async fn write(
        run_dir: &Path,
        def: &LanguageDef,
        file_name: &str,
        body: &str,
        module_src: Option<&str>,
    ) -> Result<Self, AppError> {
        let script = run_dir.join(file_name);
        tokio::fs::write(&script, materialize(def, body))
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("write temp script: {e}"),
            })?;
        // 守卫先于模块建立：模块写失败时已落盘的脚本随之清掉
        let mut files = TempFiles {
            paths: vec![script],
        };
        if let Some(src) = module_src {
            let module = run_dir.join(params_module_file(def));
            tokio::fs::write(&module, materialize(def, src))
                .await
                .map_err(|e| AppError::InternalError {
                    message: format!("write params module: {e}"),
                })?;
            files.paths.push(module);
        }
        Ok(files)
    }

    pub fn path(&self) -> &Path {
        &self.paths[0]
    }
}

impl Drop for TempFiles {
    fn drop(&mut self) {
        // Drop 不能 await；同步删除，失败无害（孤儿清理兜底）
        for path in &self.paths {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{FormatterKind, ModuleKind};
    use crate::test_support::TempDir;
    use std::collections::BTreeMap;

    fn language(
        line_endings: LineEndings,
        bom: bool,
        prelude: &str,
        launch: LaunchStyle,
    ) -> LanguageDef {
        LanguageDef {
            id: "x".into(),
            label: "x".into(),
            built_in: false,
            extension: "cmd".into(),
            line_endings,
            bom,
            prelude: prelude.into(),
            launch,
            default_program: String::new(),
            default_args: String::new(),
            env: BTreeMap::new(),
            params_module: ModuleKind::None,
            formatter: FormatterKind::None,
            probe: String::new(),
            editor_language: String::new(),
        }
    }

    #[test]
    fn materialize_follows_language_rules() {
        let plain = language(LineEndings::Preserve, false, "", LaunchStyle::Argv);
        assert_eq!(materialize(&plain, "a\r\nb"), "a\r\nb".as_bytes());

        let bom = language(LineEndings::Preserve, true, "", LaunchStyle::Argv);
        assert_eq!(materialize(&bom, "a"), "\u{feff}a".as_bytes());

        // 前置行之后才轮到正文
        let prelude = language(
            LineEndings::Preserve,
            false,
            "@chcp 65001>nul\n",
            LaunchStyle::Argv,
        );
        assert_eq!(
            materialize(&prelude, "echo hi"),
            "@chcp 65001>nul\necho hi".as_bytes()
        );

        let lf = language(LineEndings::Lf, false, "", LaunchStyle::Argv);
        assert_eq!(materialize(&lf, "a\r\nb"), "a\nb".as_bytes());

        // CRLF：统一换行并补上结尾换行
        let crlf = language(LineEndings::Crlf, false, "", LaunchStyle::CommandLine);
        assert_eq!(materialize(&crlf, "a\r\nb"), "a\r\nb\r\n".as_bytes());
    }

    #[test]
    fn plan_and_display_for_both_launch_styles() {
        let argv = language(LineEndings::Preserve, false, "", LaunchStyle::Argv);
        let script = Path::new("C:/tmp/run-x.py");
        let prefix = ["-u".to_string()];
        let dyn_args = ["--k".to_string(), "a b".to_string()];
        assert_eq!(
            build_plan(&argv, "python", &prefix, script, &dyn_args),
            LaunchPlan {
                program: "python".into(),
                args: vec![
                    "-u".into(),
                    "C:/tmp/run-x.py".into(),
                    "--k".into(),
                    "a b".into()
                ],
                raw_arg: None,
            }
        );
        assert_eq!(
            display_command(&argv, "py script", &prefix, "my script", &dyn_args),
            r#""py script" -u "my script.cmd" --k "a b""#
        );

        let cmd = language(
            LineEndings::Crlf,
            false,
            "@chcp 65001>nul",
            LaunchStyle::CommandLine,
        );
        let prefix = ["/d".to_string(), "/s".to_string(), "/c".to_string()];
        // 路径带空格：整段命令行作为一个原样参数，外面包一层引号
        assert_eq!(
            build_plan(
                &cmd,
                "cmd.exe",
                &prefix,
                Path::new("C:/a b/run-x.cmd"),
                &dyn_args
            ),
            LaunchPlan {
                program: "cmd.exe".into(),
                args: prefix.to_vec(),
                raw_arg: Some(" \"\"C:/a b/run-x.cmd\" --k \"a b\"\"".into()),
            }
        );
        assert_eq!(
            display_command(
                &cmd,
                "cmd.exe",
                &prefix,
                "demo",
                &["--limit".to_string(), String::new()]
            ),
            "cmd.exe /d /s /c \"\"demo.cmd\" --limit \"\"\""
        );
    }

    #[test]
    fn env_defaults_only_fill_unset_and_expand_script_dir() {
        let mut def = language(LineEndings::Preserve, false, "", LaunchStyle::Argv);
        def.env = BTreeMap::from([
            ("LUA_PATH".to_string(), "{scriptDir}/?.lua;;".to_string()),
            ("PYTHONIOENCODING".to_string(), "utf-8".to_string()),
        ]);
        let mut env = HashMap::from([("pythonioencoding".to_string(), "gbk".to_string())]);
        apply_env_defaults(&def, &mut env, Path::new("C:/run dir"));
        assert_eq!(env["LUA_PATH"], "C:/run dir/?.lua;;");
        // 任意大小写的显式设置都算设过
        assert_eq!(env["pythonioencoding"], "gbk");
        assert_eq!(env.len(), 2);
    }

    #[tokio::test]
    async fn temp_files_write_and_cleanup() {
        let dir = TempDir::new("launch");
        let mut def = language(LineEndings::Crlf, true, "", LaunchStyle::Argv);
        def.params_module = ModuleKind::Python;
        let (script, module) = {
            let files =
                TempFiles::write(dir.path(), &def, "run-x.cmd", "echo hi", Some("# params"))
                    .await
                    .unwrap();
            let script = files.path().to_path_buf();
            let module = dir.path().join(params_module_file(&def));
            assert_eq!(
                std::fs::read(&script).unwrap(),
                "\u{feff}echo hi\r\n".as_bytes()
            );
            // 模块文件走同一套换行与 BOM 规则
            assert_eq!(
                std::fs::read(&module).unwrap(),
                "\u{feff}# params\r\n".as_bytes()
            );
            (script, module)
        };
        assert!(!script.exists(), "drop must remove the script");
        assert!(!module.exists(), "drop must remove the params module");
    }
}
