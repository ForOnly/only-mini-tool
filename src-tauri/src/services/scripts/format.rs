//! black 格式化：`python -m black --quiet -`，stdin 进 stdout 出。

use std::path::Path;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::venvs_dir;
use crate::infrastructure::process::{capture_once, CaptureError};
use crate::services::python_env::PythonEnv;

use super::{prepare, ScriptsService};

/// spawn + black import 冷启动余量。
const FORMAT_TIMEOUT: Duration = Duration::from_secs(30);

impl ScriptsService {
    /// 轻量 spawn（不占 runner 单飞）；解释器链与 Run 刻意不对称：
    /// **默认 workspace `.venv` > 全局 python**（不读脚本绑定、不读「设为默认」命名 venv）。
    /// 全链路 tracing（`[scripts.format]` 前缀，设置页日志面板可 grep 诊断）。
    pub async fn format_code(
        app: &AppHandle,
        db: &Database,
        code: &str,
    ) -> Result<String, AppError> {
        let started = Instant::now();
        let settings = Self::get_settings(db)?;
        let ws = settings.default_workspace.trim();
        let venv_python = if !ws.is_empty() {
            PythonEnv::venv_python_at(Path::new(ws))
        } else {
            None
        };
        let chain_source = if venv_python.is_some() {
            "workspace .venv"
        } else {
            "global python"
        };
        let interpreter =
            prepare::resolve_interpreter(venv_python.as_deref(), &settings.python_path);
        if interpreter.is_empty() {
            return Err(AppError::coded("scripts.interpreter_empty", ""));
        }
        tracing::info!(
            "[scripts.format] interpreter={} (chain: {}) code_bytes={}",
            interpreter,
            chain_source,
            code.len()
        );

        // cwd 固定 venvs 目录：防 mise/pyenv shim 按进程目录解析（无 cwd 继承 app 目录）
        let mut cmd = tokio::process::Command::new(&interpreter);
        cmd.args(["-m", "black", "--quiet", "-"])
            .current_dir(venvs_dir(app)?);
        let out = capture_once(cmd, Some(code.as_bytes().to_vec()), FORMAT_TIMEOUT)
            .await
            .map_err(|e| match e {
                CaptureError::Spawn(e) => {
                    AppError::coded("scripts.python_unusable", format!("{interpreter}: {e}"))
                }
                CaptureError::Wait(e) => {
                    tracing::warn!("[scripts.format] wait failed: {e}");
                    AppError::coded("scripts.black_failed", format!("wait: {e}"))
                }
                CaptureError::Timeout => {
                    tracing::warn!("[scripts.format] timed out after 30s");
                    AppError::coded("scripts.black_timeout", "")
                }
            })?;

        if out.status.success() {
            let formatted = String::from_utf8_lossy(&out.stdout).into_owned();
            tracing::info!(
                "[scripts.format] ok: out_bytes={} changed={} elapsed={}ms",
                formatted.len(),
                formatted.len() != code.len(),
                started.elapsed().as_millis()
            );
            Ok(formatted)
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
            let trimmed = stderr.trim();
            let kind = classify_black_failure(trimmed);
            // 末尾 200 字符（双 reverse 保序，避免直接 rev().take 倒序）
            let stderr_tail: String = trimmed
                .chars()
                .rev()
                .take(200)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            tracing::warn!(
                "[scripts.format] failed: exit={:?} kind={} stderr_tail={:?}",
                out.status.code(),
                kind,
                stderr_tail
            );
            // 未装 / 损坏：detail 是解释器路径，用户据此知道该往哪个环境装
            let (code, detail) = match kind {
                "missing" => ("scripts.black_missing", interpreter.as_str()),
                "broken" => ("scripts.black_broken", interpreter.as_str()),
                _ => ("scripts.black_failed", trimmed),
            };
            Err(AppError::coded(code, detail))
        }
    }
}

/// black 失败分类：missing（未装）/ broken（损坏或同名包遮蔽）/ other。
fn classify_black_failure(stderr: &str) -> &'static str {
    let broken = stderr.contains("black.__main__")
        || stderr.contains("is a package and cannot be directly executed");
    if broken {
        return "broken";
    }
    // 真未装：带引号，或裸 `No module named black` 且非 __main__ 变体
    let missing = stderr.contains("No module named 'black'")
        || (stderr.contains("No module named black") && !stderr.contains("black.__main__"));
    if missing {
        "missing"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_black_failure_kinds() {
        assert_eq!(
            classify_black_failure("ModuleNotFoundError: No module named 'black'"),
            "missing"
        );
        assert_eq!(
            classify_black_failure(
                "No module named black.__main__; 'black' is a package and cannot be directly executed"
            ),
            "broken"
        );
        assert_eq!(
            classify_black_failure("SyntaxError: invalid syntax"),
            "other"
        );
    }
}
