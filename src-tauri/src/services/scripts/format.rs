//! black 格式化：按语言的 `formatter` 能力，用脚本实际生效的运行时执行
//! `程序 -m black --quiet -`，stdin 进 stdout 出。与运行同源：脚本用哪个环境跑，就用哪个环境格式化。

use std::time::{Duration, Instant};

use tauri::AppHandle;

use crate::domain::FormatterKind;
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::{scripts_fallback_workspace, scripts_run_dir};
use crate::infrastructure::process::{capture_once, CaptureError};

use super::ScriptsService;

/// spawn + black import 冷启动余量。
const FORMAT_TIMEOUT: Duration = Duration::from_secs(30);

impl ScriptsService {
    /// 轻量 spawn（不占 runner 单飞）。语言没有格式化能力，或没有可用运行时，带码报错。
    /// 全链路 tracing（`[scripts.format]` 前缀，设置页日志面板可 grep 诊断）。
    pub async fn format_code(
        app: &AppHandle,
        db: &Database,
        script_id: i64,
        code: &str,
    ) -> Result<String, AppError> {
        let started = Instant::now();
        let script = Self::get(db, script_id)?;
        let run_dir = scripts_run_dir(app)?;
        let target = Self::resolve_run_target(db, &script, scripts_fallback_workspace(app)?)?;
        if target.language.formatter == FormatterKind::None {
            return Err(AppError::coded(
                "scripts.format_unsupported",
                &target.language.label,
            ));
        }
        let runtime = target
            .runtime
            .as_ref()
            .ok_or_else(|| AppError::coded("scripts.runtime_missing", &target.language.label))?;
        let interpreter = &runtime.program;
        tracing::info!(
            "[scripts.format] interpreter={} runtime=\"{}\" code_bytes={}",
            interpreter,
            runtime.name,
            code.len()
        );

        // cwd 固定应用缓存目录：中性目录，防 mise/pyenv shim 按目录解析（无 cwd 继承 app 目录）
        let mut cmd = tokio::process::Command::new(interpreter);
        cmd.args(["-m", "black", "--quiet", "-"])
            .current_dir(&run_dir);
        let out = capture_once(cmd, Some(code.as_bytes().to_vec()), FORMAT_TIMEOUT)
            .await
            .map_err(|e| match e {
                CaptureError::Spawn(e) => {
                    AppError::coded("scripts.runtime_unusable", format!("{interpreter}: {e}"))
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
            // 未装 / 损坏：detail 是程序路径，用户据此知道该往哪个环境装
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
