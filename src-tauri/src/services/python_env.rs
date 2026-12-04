//! Python 环境：venv 引用解析、解释器探测、托管 venv 列表、解释器可用性探测。
//!
//! 脚本运行、终端激活共用这一套解析。venv 引用两种形态：`".venv"` = 默认 workspace 下；
//! 命名 venv = `{app_data}/venvs/<name>/`（工具托管）。

use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::AppHandle;

use crate::domain::{ScriptVenvSummary, SETTING_SCRIPTS_DEFAULT_WORKSPACE};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::venvs_dir;
use crate::infrastructure::process::{capture_once, CaptureError};
use crate::services::settings_service::SettingsService;

pub struct PythonEnv;

impl PythonEnv {
    /// 命名 venv 名称校验：`^[A-Za-z0-9_-]{1,64}$`（白名单即防路径穿越）。
    pub fn validate_venv_name(name: &str) -> Result<String, AppError> {
        let trimmed = name.trim();
        let valid = !trimmed.is_empty()
            && trimmed.len() <= 64
            && trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !valid {
            return Err(AppError::coded("scripts.venv_name_invalid", trimmed));
        }
        Ok(trimmed.to_string())
    }

    /// 规范化 venv 引用：`".venv"` 保留；命名走白名单校验。
    pub fn normalize_venv_ref(name: &str) -> Result<String, AppError> {
        let trimmed = name.trim();
        if trimmed == ".venv" {
            Ok(".venv".into())
        } else {
            Self::validate_venv_name(trimmed)
        }
    }

    /// venv 根目录下的平台 python 可执行路径。
    fn python_path_at(venv_root: &Path) -> PathBuf {
        if cfg!(windows) {
            venv_root.join("Scripts").join("python.exe")
        } else {
            venv_root.join("bin").join("python")
        }
    }

    /// 探测 venv 根目录下的平台 python 可执行（存在才返回路径字符串）。
    /// 同步探测：单次元数据查询，同步命令（终端创建）与 async 命令共用。
    pub fn python_exists(venv_root: &Path) -> Option<String> {
        let candidate = Self::python_path_at(venv_root);
        let exists = candidate.try_exists().unwrap_or(false);
        exists.then(|| candidate.to_string_lossy().into_owned())
    }

    /// workspace 下 `.venv` 的解释器路径（存在才返回）。
    pub fn venv_python_at(workspace: &Path) -> Option<String> {
        Self::python_exists(&workspace.join(".venv"))
    }

    /// 命名 venv 的解释器路径（`venvs/<name>/`，存在才返回）。
    pub fn named_venv_python(app: &AppHandle, name: &str) -> Option<String> {
        let root = venvs_dir(app).ok()?;
        Self::python_exists(&root.join(name))
    }

    /// 解析 venv 根目录（严格）：不存在或 workspace 未配置 → 带码错误。
    pub fn require_venv_root(
        app: &AppHandle,
        db: &Database,
        name: &str,
    ) -> Result<PathBuf, AppError> {
        let Some(dir) = Self::venv_root_dir(app, db, name)? else {
            return Err(AppError::coded("scripts.workspace_not_configured", ""));
        };
        if Self::python_exists(&dir).is_none() {
            return Err(AppError::coded("scripts.venv_not_found", name));
        }
        Ok(dir)
    }

    /// 解析 venv 根目录（容错，与运行链一致）：不存在或 workspace 未配置 → None
    /// （调用方跳过激活）。
    pub fn venv_root_if_exists(
        app: &AppHandle,
        db: &Database,
        name: &str,
    ) -> Result<Option<PathBuf>, AppError> {
        Ok(Self::venv_root_dir(app, db, name)?.filter(|dir| Self::python_exists(dir).is_some()))
    }

    /// 引用 → 根目录：`".venv"` = 默认 workspace 下（workspace 未配置为 None）；
    /// 命名 = `venvs/<name>/`。
    fn venv_root_dir(
        app: &AppHandle,
        db: &Database,
        name: &str,
    ) -> Result<Option<PathBuf>, AppError> {
        if name == ".venv" {
            let workspace = Self::default_workspace(db)?;
            return Ok((!workspace.is_empty()).then(|| Path::new(&workspace).join(".venv")));
        }
        let name = Self::validate_venv_name(name)?;
        Ok(Some(venvs_dir(app)?.join(name)))
    }

    /// 默认 workspace（`scripts.default_workspace`，trim 后；未配置为空串）。
    fn default_workspace(db: &Database) -> Result<String, AppError> {
        Ok(SettingsService::get(db, SETTING_SCRIPTS_DEFAULT_WORKSPACE)?
            .unwrap_or_default()
            .trim()
            .to_string())
    }

    /// venv 列表：托管 `venvs/` 扫描 + 默认 workspace `.venv` 特殊条目。
    pub async fn list_venvs(
        app: &AppHandle,
        db: &Database,
    ) -> Result<Vec<ScriptVenvSummary>, AppError> {
        let mut out = Vec::new();
        let root = venvs_dir(app)?;
        if let Ok(mut entries) = tokio::fs::read_dir(&root).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let name = entry.file_name().to_string_lossy().into_owned();
                if Self::validate_venv_name(&name).is_err() {
                    continue; // 非法目录名不纳入管理
                }
                let venv_root = entry.path();
                if let Some(py) = Self::python_exists(&venv_root) {
                    let python_version = Self::read_venv_version(&venv_root).await;
                    out.push(ScriptVenvSummary {
                        name,
                        python_path: py,
                        python_version,
                        workspace: false,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));

        let workspace = Self::default_workspace(db)?;
        if !workspace.is_empty() {
            let venv_root = Path::new(&workspace).join(".venv");
            if let Some(py) = Self::python_exists(&venv_root) {
                let python_version = Self::read_venv_version(&venv_root).await;
                out.push(ScriptVenvSummary {
                    name: ".venv".into(),
                    python_path: py,
                    python_version,
                    workspace: true,
                });
            }
        }
        Ok(out)
    }

    /// 读 venv 根目录 `pyvenv.cfg` 的 `version =`（venv 标准产物；读不到为 None）。
    async fn read_venv_version(venv_root: &Path) -> Option<String> {
        let cfg = tokio::fs::read_to_string(venv_root.join("pyvenv.cfg"))
            .await
            .ok()?;
        parse_pyvenv_version(&cfg)
    }

    /// 轻量探测 python 可用性（独立 spawn，不占运行单飞；继承进程 env）。
    /// cwd 用调用方指定的真实场景目录（如 venvs 根——mise/pyenv shim 按目录解析）。
    /// 不可用时统一报 `scripts.python_unusable`，细节是「启动失败 / 超时 / 非零退出」的原文。
    pub async fn probe_python(python: &str, probe_cwd: &Path) -> Result<(), AppError> {
        let mut cmd = tokio::process::Command::new(python);
        cmd.arg("--version").current_dir(probe_cwd);
        let output = capture_once(cmd, None, Duration::from_secs(10))
            .await
            .map_err(|e| match e {
                CaptureError::Spawn(e) | CaptureError::Wait(e) => {
                    AppError::coded("scripts.python_unusable", format!("{python}: {e}"))
                }
                CaptureError::Timeout => AppError::coded(
                    "scripts.python_unusable",
                    format!("{python} --version timed out (10s)"),
                ),
            })?;
        if output.status.success() {
            return Ok(());
        }
        let detail = String::from_utf8_lossy(if output.stderr.is_empty() {
            &output.stdout
        } else {
            &output.stderr
        });
        Err(AppError::coded(
            "scripts.python_unusable",
            format!(
                "{python} --version exit {}: {}",
                output.status.code().unwrap_or(-1),
                detail.trim()
            ),
        ))
    }
}

/// 解析 `pyvenv.cfg` 内容中的版本行（容忍空格变体：`version = x` / `version=x`）。
fn parse_pyvenv_version(content: &str) -> Option<String> {
    content.lines().find_map(|line| {
        let line = line.trim();
        line.strip_prefix("version")
            .map(str::trim_start)
            .and_then(|rest| rest.strip_prefix('='))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn venv_name_rules() {
        assert_eq!(
            PythonEnv::validate_venv_name(" web-scraper ").unwrap(),
            "web-scraper"
        );
        assert_eq!(PythonEnv::validate_venv_name("a").unwrap(), "a");
        assert_eq!(PythonEnv::validate_venv_name("_1").unwrap(), "_1");

        for bad in [
            "",
            "  ",
            "a/b",
            "..",
            "a b",
            "名",
            "a$b",
            "a".repeat(65).as_str(),
        ] {
            assert!(
                matches!(
                    PythonEnv::validate_venv_name(bad),
                    Err(AppError::Coded {
                        code: "scripts.venv_name_invalid",
                        ..
                    })
                ),
                "venv name {bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn venv_ref_normalization() {
        assert_eq!(PythonEnv::normalize_venv_ref(" .venv ").unwrap(), ".venv");
        assert_eq!(PythonEnv::normalize_venv_ref(" dev ").unwrap(), "dev");
        assert!(PythonEnv::normalize_venv_ref("a/b").is_err());
    }

    fn bin_dir() -> &'static str {
        if cfg!(windows) {
            "Scripts"
        } else {
            "bin"
        }
    }

    #[test]
    fn python_exists_requires_platform_binary() {
        let base = std::env::temp_dir().join(format!("omt-pyenv-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).expect("create temp dir");
        assert_eq!(
            PythonEnv::python_exists(&base),
            None,
            "empty dir is not a venv"
        );

        // 托管 venv 形态：<root>/Scripts/python.exe
        let named = base.join("named");
        std::fs::create_dir_all(named.join(bin_dir())).expect("create bin dir");
        std::fs::write(PythonEnv::python_path_at(&named), b"").expect("create python stub");
        let found = PythonEnv::python_exists(&named).expect("venv python must be found");
        assert_eq!(Path::new(&found), PythonEnv::python_path_at(&named));

        // workspace 形态：<ws>/.venv/Scripts/python.exe
        let workspace = base.join("ws");
        let dot = workspace.join(".venv");
        std::fs::create_dir_all(dot.join(bin_dir())).expect("create ws bin dir");
        std::fs::write(PythonEnv::python_path_at(&dot), b"").expect("create ws python stub");
        assert!(PythonEnv::venv_python_at(&workspace).is_some());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn parse_pyvenv_version_variants() {
        let cfg = "home = C:\\Python311\ninclude-system-site-packages = false\nversion = 3.11.15\n";
        assert_eq!(parse_pyvenv_version(cfg).as_deref(), Some("3.11.15"));
        assert_eq!(
            parse_pyvenv_version("version=3.9\n").as_deref(),
            Some("3.9")
        );
        assert_eq!(parse_pyvenv_version("home = x\n").as_deref(), None);
        assert_eq!(parse_pyvenv_version("").as_deref(), None);
    }

    #[tokio::test]
    async fn read_venv_version_from_venv_dir() {
        let dir = std::env::temp_dir().join(format!("omt-venv-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp venv dir");
        std::fs::write(
            dir.join("pyvenv.cfg"),
            "home = C:\\Python311\nversion = 3.11.15\n",
        )
        .expect("write pyvenv.cfg");
        assert_eq!(
            PythonEnv::read_venv_version(&dir).await.as_deref(),
            Some("3.11.15")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn probe_python_rejects_missing_program() {
        let err = PythonEnv::probe_python(
            "definitely-not-a-real-python-xyz",
            std::env::temp_dir().as_path(),
        )
        .await
        .expect_err("missing program must fail");
        assert!(
            matches!(
                err,
                AppError::Coded {
                    code: "scripts.python_unusable",
                    ..
                }
            ),
            "got: {err:?}"
        );
    }

    #[tokio::test]
    async fn probe_python_accepts_version_flag_program() {
        // robocopy 带未知参数 exit 16——验证非零退出被拒
        if !cfg!(windows) {
            return;
        }
        let err = PythonEnv::probe_python("robocopy", std::env::temp_dir().as_path())
            .await
            .expect_err("robocopy --version exits non-zero");
        let AppError::Coded { code, message } = err else {
            panic!("expected coded error");
        };
        assert_eq!(code, "scripts.python_unusable");
        assert!(message.contains("exit 16"), "got: {message}");
    }
}
