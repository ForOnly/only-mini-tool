//! venv 创建与删除：创建复用执行内核（`python -m venv`），删除带引用检查与路径防护。
//! venv 的解析、探测、列表在 `services::python_env`。

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::AppHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::domain::{ScriptRunStatus, ScriptsSettingsBundle};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::venvs_dir;
use crate::repository::scripts::ScriptsRepo;
use crate::services::python_env::PythonEnv;

use super::run::RUN_TIMEOUT_SECS;
use super::runner::{spawn_and_stream, SpawnOptions};
use super::{prepare, ScriptsService};

/// venv 创建的独立单飞开关：同一时刻只允许一个创建任务，且不占运行注册表（建 venv 时仍可跑脚本）。
static VENV_CREATING: AtomicBool = AtomicBool::new(false);

/// 创建任务的占用守卫：任何出口（含 panic 展开）都复位开关。
struct VenvCreateGuard;

impl VenvCreateGuard {
    fn acquire() -> Option<Self> {
        VENV_CREATING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| VenvCreateGuard)
    }
}

impl Drop for VenvCreateGuard {
    fn drop(&mut self) {
        VENV_CREATING.store(false, Ordering::Release);
    }
}

/// 先整目录改名再删：有进程占着里面的文件（终端、IDE、格式化中的 black）时改名直接失败，
/// 目录原样保留；直接删目录会删到一半才报错，留下残缺的 venv。
/// 改名后的目录名带 `.`，过不了名称白名单，不进列表，也不挡同名 venv 重建。
async fn remove_venv_dir(dir: &Path) -> Result<(), AppError> {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let staging = dir.with_file_name(format!("{name}.removing-{}", Uuid::new_v4()));
    tokio::fs::rename(dir, &staging)
        .await
        .map_err(|e| AppError::coded("scripts.venv_remove_failed", e.to_string()))?;
    if let Err(e) = tokio::fs::remove_dir_all(&staging).await {
        tracing::warn!(
            "[scripts.venv] partially removed, left at {}: {e}",
            staging.display()
        );
        return Err(AppError::coded("scripts.venv_remove_failed", e.to_string()));
    }
    Ok(())
}

impl ScriptsService {
    /// 在全局默认 workspace 创建 `.venv`（复用执行内核，独立单飞）。
    pub async fn create_venv(db: &Database) -> Result<(), AppError> {
        let settings = Self::get_settings(db)?;
        let workspace = settings.default_workspace.trim();
        if workspace.is_empty() {
            return Err(AppError::coded("scripts.workspace_not_configured", ""));
        }
        let dir = Path::new(workspace).join(".venv");
        if PythonEnv::python_exists(&dir).is_some() {
            return Ok(()); // 已存在：幂等
        }
        Self::spawn_venv_create(&settings, &dir).await
    }

    /// 创建命名 venv（工具托管 `venvs/<name>/`）。
    pub async fn create_named_venv(
        app: &AppHandle,
        db: &Database,
        name: &str,
    ) -> Result<(), AppError> {
        let name = PythonEnv::validate_venv_name(name)?;
        let settings = Self::get_settings(db)?;
        let root = venvs_dir(app)?;
        tokio::fs::create_dir_all(&root)
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("create venvs dir: {e}"),
            })?;
        let dir = root.join(&name);
        if PythonEnv::python_exists(&dir).is_some() {
            return Ok(()); // 已存在：幂等
        }
        Self::spawn_venv_create(&settings, &dir).await
    }

    /// venv 创建单飞守卫下执行 `python -m venv <dir>`。
    async fn spawn_venv_create(
        settings: &ScriptsSettingsBundle,
        dir: &Path,
    ) -> Result<(), AppError> {
        let _guard =
            VenvCreateGuard::acquire().ok_or_else(|| AppError::coded("scripts.venv_busy", ""))?;
        Self::venv_create_registered(settings, dir).await
    }

    async fn venv_create_registered(
        settings: &ScriptsSettingsBundle,
        dir: &Path,
    ) -> Result<(), AppError> {
        let venv_started = Instant::now();
        let python = settings.python_path.trim();
        tracing::info!(
            "[scripts.venv] create start: dir={} python={}",
            dir.display(),
            python
        );
        let mut env = prepare::merge_env(
            std::env::vars().collect(),
            &settings.env,
            &HashMap::new(),
            &[],
        );
        prepare::ensure_stdio_utf8(&mut env);

        // cwd 取目标父目录（workspace 场景即 workspace 本身）；不存在则创建
        let cwd = dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| dir.to_path_buf());
        tokio::fs::create_dir_all(&cwd)
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("create venv parent dir: {e}"),
            })?;

        let result = match spawn_and_stream(
            SpawnOptions {
                interpreter: python.to_string(),
                args: vec![
                    "-m".into(),
                    "venv".into(),
                    dir.to_string_lossy().into_owned(),
                ],
                cwd,
                env,
                stdin_json: serde_json::json!({}),
                timeout: Duration::from_secs(RUN_TIMEOUT_SECS),
                on_output: None,
            },
            CancellationToken::new(),
        )
        .await
        {
            Ok(outcome) if outcome.status == ScriptRunStatus::Completed => {
                tracing::info!(
                    "[scripts.venv] create ok: dir={} elapsed={}ms",
                    dir.display(),
                    venv_started.elapsed().as_millis()
                );
                Ok(())
            }
            Ok(outcome) => {
                let stderr = outcome.stderr.trim();
                let stdout = outcome.stdout.trim();
                let output = if stderr.is_empty() { stdout } else { stderr };
                let exit = outcome
                    .exit_code
                    .map_or_else(|| "none".to_string(), |code| code.to_string());
                let step = format!("{python} -m venv");
                let err = match outcome.status {
                    // 超时与「失败」分开报：超时不是环境问题，重试同一命令没有意义
                    ScriptRunStatus::TimedOut => AppError::coded(
                        "scripts.venv_create_failed",
                        format!("{step} timed out ({RUN_TIMEOUT_SECS}s)"),
                    ),
                    // exit 9009 = Windows「找不到命令」；空输出非零退出多为 shim（mise/pyenv）
                    // 在当前目录解析失败——两种情况 python 都没真正跑起来
                    _ if outcome.exit_code == Some(9009) || output.is_empty() => AppError::coded(
                        "scripts.python_unusable",
                        format!("{step} exited with {exit} and no output"),
                    ),
                    _ => AppError::coded(
                        "scripts.venv_create_failed",
                        format!("{step} exited with {exit}: {output}"),
                    ),
                };
                tracing::warn!(
                    "[scripts.venv] create failed: dir={} exit={:?} status={} output={:?} elapsed={}ms",
                    dir.display(),
                    outcome.exit_code,
                    outcome.status.as_str(),
                    output,
                    venv_started.elapsed().as_millis()
                );
                Err(err)
            }
            Err(e) => {
                tracing::warn!(
                    "[scripts.venv] create error: dir={} err={} elapsed={}ms",
                    dir.display(),
                    e,
                    venv_started.elapsed().as_millis()
                );
                Err(e)
            }
        };

        if result.is_err() {
            // 失败清理半成品目录：python -m venv 在残留目录上必然再失败（该名称将永久失败）
            tracing::warn!("[scripts.venv] create cleanup: dir={}", dir.display());
            if let Err(clean_err) = tokio::fs::remove_dir_all(dir).await {
                // NotFound = 目录本就不存在（如 spawn 未成功）——无残留，静默
                if clean_err.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!("[scripts.venv] create cleanup failed: {clean_err}");
                }
            }
        }
        result
    }

    /// 删除 venv。`name == ".venv"` 删默认 workspace 下的 `.venv`（特殊条目）；
    /// 命名 venv 三重防护：白名单、canonicalize 仍在 `venvs/` 前缀下、
    /// 引用检查（脚本绑定或全局启用时拒绝）。
    pub async fn delete_venv(app: &AppHandle, db: &Database, name: &str) -> Result<(), AppError> {
        if name == ".venv" {
            let settings = Self::get_settings(db)?;
            let ws = settings.default_workspace.trim();
            if ws.is_empty() {
                return Err(AppError::coded("scripts.workspace_not_configured", ""));
            }
            let dir = Path::new(ws).join(".venv");
            remove_venv_dir(&dir).await?;
            return Ok(());
        }

        let name = PythonEnv::validate_venv_name(name)?;

        // 引用检查：脚本绑定
        let bound: Vec<String> = db.with_conn(|conn| ScriptsRepo::names_by_venv(conn, &name))?;
        if !bound.is_empty() {
            return Err(AppError::coded(
                "scripts.venv_bound",
                format!("{name}: {}", bound.join(", ")),
            ));
        }
        // 引用检查：全局启用
        let settings = Self::get_settings(db)?;
        if settings.venv.trim() == name {
            return Err(AppError::coded(
                "scripts.venv_globally_enabled",
                name.as_str(),
            ));
        }

        // 路径防护：canonicalize 后必须仍在 venvs 根下
        let root = venvs_dir(app)?;
        let dir = root.join(&name);
        let root_canon =
            tokio::fs::canonicalize(&root)
                .await
                .map_err(|e| AppError::InternalError {
                    message: format!("resolve venvs dir: {e}"),
                })?;
        let dir_canon = tokio::fs::canonicalize(&dir)
            .await
            .map_err(|_| AppError::coded("scripts.venv_not_found", name.as_str()))?;
        if !dir_canon.starts_with(&root_canon) {
            return Err(AppError::ValidationError {
                message: "venv path escapes the managed venvs directory".into(),
            });
        }
        remove_venv_dir(&dir_canon).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 「先改名再删」的前提：目录里有文件被占用时，改名整步失败，什么都不会被删掉
    #[cfg(windows)]
    #[tokio::test]
    async fn remove_venv_dir_refuses_while_a_file_inside_is_open() {
        let base = std::env::temp_dir().join(format!("omt-venv-{}", Uuid::new_v4()));
        let dir = base.join("demo");
        let python = dir.join("Scripts").join("python.exe");
        std::fs::create_dir_all(dir.join("Scripts")).unwrap();
        std::fs::write(&python, b"bin").unwrap();

        let held = std::fs::File::open(&python).unwrap();
        let err = remove_venv_dir(&dir).await.expect_err("must refuse");
        assert!(
            matches!(
                err,
                AppError::Coded {
                    code: "scripts.venv_remove_failed",
                    ..
                }
            ),
            "got: {err:?}"
        );
        assert!(python.exists(), "nothing inside may be deleted");

        drop(held);
        remove_venv_dir(&dir).await.unwrap();
        assert!(!dir.exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn venv_create_guard_is_exclusive_and_released_on_drop() {
        let first = VenvCreateGuard::acquire().expect("first acquire");
        assert!(
            VenvCreateGuard::acquire().is_none(),
            "second acquire rejected"
        );
        drop(first);
        assert!(!VENV_CREATING.load(Ordering::Acquire));
        drop(VenvCreateGuard::acquire().expect("released after drop"));
    }
}
