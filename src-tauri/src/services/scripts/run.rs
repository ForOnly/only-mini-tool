//! 运行编排 + 单飞策略：解析 cwd/venv → 准备临时脚本与参数模块 → 交给 runner 执行 → 落运行历史。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::AppHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::domain::{
    ScriptDto, ScriptRunRecord, ScriptRunRequest, ScriptRunResult, ScriptsSettingsBundle,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::scripts_run_dir;
use crate::infrastructure::process::process_env;
use crate::repository::script_runs::{NewScriptRun, ScriptRunsRepo};
use crate::services::python_env::PythonEnv;

use super::prepare::{self, TempScriptGuard};
use super::runner::{spawn_and_stream, OutputSink, ScriptRunRegistry, SpawnOptions};
use super::{validate, ScriptsService};

/// 单次运行硬编码超时（不进 settings，Won't：scripts.timeout_ms）。
pub const RUN_TIMEOUT_SECS: u64 = 300;

/// cwd + venv 候选链解析结果（run 与终端共用）。
pub struct ResolvedRunTarget {
    /// 生效工作目录
    pub cwd: PathBuf,
    /// 脚本绑定的 venv 引用（原始名；未绑定为 None——即使 venv 缺失也保留绑定名）
    pub bound_venv: Option<String>,
    /// 实际提供解释器的 venv 引用（绑定名 / 全局启用名 / ".venv"）；None = 全局 python
    pub venv_effective: Option<String>,
    /// 生效 venv 的解释器绝对路径（探测失败/无 venv 为 None）
    pub venv_python: Option<String>,
}

/// 运行登记的占用守卫：任何出口（含 panic 展开、future 被丢弃）都注销。
/// 不注销的话，一次 panic 之后会一直报已有脚本在运行，直到重启应用。
struct RunRegistration<'a> {
    registry: &'a ScriptRunRegistry,
    run_id: Uuid,
}

impl Drop for RunRegistration<'_> {
    fn drop(&mut self) {
        self.registry.unregister(&self.run_id);
    }
}

impl ScriptsService {
    /// 取消当前运行（无运行时为无害空操作）。
    pub fn cancel_run() {
        ScriptRunRegistry::global().cancel_all();
    }

    pub async fn run(
        app: &AppHandle,
        db: &Database,
        payload: ScriptRunRequest,
        on_output: Option<OutputSink>,
    ) -> Result<ScriptRunResult, AppError> {
        // 单飞策略：registry 原子 check+insert（机制与策略分离）
        let registry = ScriptRunRegistry::global();
        let run_id = Uuid::new_v4();
        let Some(token) = registry.try_register(run_id) else {
            return Err(AppError::ScriptsBusy {
                message: "a script is already running".into(),
            });
        };
        let _registration = RunRegistration { registry, run_id };

        Self::run_registered(app, db, payload, token, on_output).await
    }

    /// 某脚本的运行历史，新的在前。
    pub fn list_runs(db: &Database, script_id: i64) -> Result<Vec<ScriptRunRecord>, AppError> {
        db.with_conn(|conn| ScriptRunsRepo::list(conn, script_id))
    }

    pub fn delete_run(db: &Database, id: i64) -> Result<(), AppError> {
        db.with_conn(|conn| ScriptRunsRepo::delete(conn, id))
    }

    pub fn clear_runs(db: &Database, script_id: i64) -> Result<(), AppError> {
        db.with_conn(|conn| ScriptRunsRepo::clear(conn, script_id))
    }

    /// cwd + venv 候选链解析（run 与终端共用；纯解析不建目录——目录创建留在调用方，
    /// run 路径时序不变）。链：脚本绑定 > 全局启用 > 生效 cwd 下 .venv，
    /// 回落规则见 `prepare::pick_venv`。
    pub fn resolve_run_target(
        app: &AppHandle,
        db: &Database,
        script: &ScriptDto,
    ) -> Result<ResolvedRunTarget, AppError> {
        let settings = Self::get_settings(db)?;
        let fallback_dir = scripts_run_dir(app)?.join("default-workspace");
        let cwd = prepare::resolve_cwd(
            script.workspace_path.as_deref(),
            &settings.default_workspace,
            fallback_dir,
        );
        let bound_venv = script
            .venv_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let probes = probe_venvs(app, &settings, bound_venv.as_deref(), &cwd);
        let (venv_effective, venv_python) =
            prepare::pick_venv(bound_venv.as_deref(), settings.venv.trim(), &probes);
        Ok(ResolvedRunTarget {
            cwd,
            bound_venv,
            venv_effective,
            venv_python,
        })
    }

    async fn run_registered(
        app: &AppHandle,
        db: &Database,
        payload: ScriptRunRequest,
        token: CancellationToken,
        on_output: Option<OutputSink>,
    ) -> Result<ScriptRunResult, AppError> {
        let script = Self::get(db, payload.script_id)?;
        let effective = prepare::effective_params(&script.params_schema, &payload.params);
        validate::validate_run_params(&script.params_schema, &effective)?;
        let settings = Self::get_settings(db)?;
        let projected =
            prepare::project_params(&script.params_schema, &effective, &settings.env_prefix);

        // 先解析 cwd，再探测其下 venv，最后定解释器（链：脚本绑定 venv > 全局启用 venv > cwd 下 .venv > 全局）
        let target = Self::resolve_run_target(app, db, &script)?;
        let cwd = target.cwd.clone();
        tokio::fs::create_dir_all(&cwd)
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("create workspace cwd: {e}"),
            })?;
        // 绑定的 venv 不存在时 pick_venv 直接落到全局 Python：把绑定名带回界面提示
        let bound_venv_missing = match (&target.bound_venv, &target.venv_python) {
            (Some(name), None) => Some(name.clone()),
            _ => None,
        };
        let interpreter =
            prepare::resolve_interpreter(target.venv_python.as_deref(), &settings.python_path);
        if interpreter.is_empty() {
            return Err(AppError::coded("scripts.interpreter_empty", ""));
        }
        let run_chain = match (target.bound_venv.as_deref(), target.venv_python.as_deref()) {
            (Some(name), _) => format!("script venv \"{name}\""),
            (None, Some(_)) => "global venv / workspace .venv".to_string(),
            (None, None) => "global python".to_string(),
        };
        tracing::info!(
            "[scripts.run] script=\"{}\" interpreter={} (chain: {})",
            script.name,
            interpreter,
            run_chain
        );

        let run_dir = scripts_run_dir(app)?;
        tokio::fs::create_dir_all(&run_dir)
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("create scripts run dir: {e}"),
            })?;
        cleanup_orphan_run_scripts(&run_dir).await;
        // 参数模块：schema → dataclass + 本次运行实例（脚本同目录，sys.path[0] 直达）
        let params_module_src = prepare::render_params_module(&script.params_schema, &effective);
        let guard = TempScriptGuard::create(&run_dir, &script.body, &params_module_src).await?;

        let mut env =
            prepare::merge_env(process_env(), &settings.env, &script.env, &projected.envs);
        prepare::ensure_stdio_utf8(&mut env);
        prepare::ensure_unbuffered(&mut env);
        // 生效 venv 时做注入式激活：脚本里再起 pip 会落到这个 venv。按名字再起 python 除外——
        // Windows 查找可执行文件先搜父进程所在目录（即基础解释器的目录），拿到的是基础解释器
        if let Some(python) = target.venv_python.as_deref() {
            // 解释器在 <venv>/Scripts/python.exe（python_env 的布局），上两级即 venv 根目录
            if let Some(root) = Path::new(python).parent().and_then(Path::parent) {
                prepare::activate_venv(&mut env, root);
            }
        }
        let command = prepare::display_command(&interpreter, &script.name, &projected.args);

        let run_started = Instant::now();
        let outcome = spawn_and_stream(
            SpawnOptions {
                interpreter,
                args: prepare::build_args(guard.path(), &projected.args),
                cwd,
                env,
                stdin_json: Value::Object(projected.stdin),
                timeout: Duration::from_secs(RUN_TIMEOUT_SECS),
                on_output,
            },
            token,
        )
        .await?;
        let duration_ms = u64::try_from(run_started.elapsed().as_millis()).unwrap_or(u64::MAX);

        tracing::info!(
            "[scripts.run] finished: script=\"{}\" exit={:?} status={} stdout_bytes={} stderr_bytes={} elapsed={}ms",
            script.name,
            outcome.exit_code,
            outcome.status.as_str(),
            outcome.stdout.len(),
            outcome.stderr.len(),
            duration_ms
        );

        // 历史只是辅助信息：进程没起来的（取消先于启动）不记，写失败也不影响结果返回
        if outcome.spawned {
            let record = NewScriptRun {
                duration_ms,
                status: outcome.status,
                exit_code: outcome.exit_code,
                venv_ref: target.venv_effective,
                command: command.clone(),
                params: effective,
            };
            if let Err(err) = db.with_conn(|conn| ScriptRunsRepo::insert(conn, script.id, &record))
            {
                tracing::warn!("[scripts.run] save run record failed: {err}");
            }
        }

        Ok(ScriptRunResult {
            exit_code: outcome.exit_code,
            status: outcome.status,
            duration_ms,
            stdout: outcome.stdout,
            stderr: outcome.stderr,
            command,
            bound_venv_missing,
        })
    }
}

/// 探测 venv 候选。命名 venv 只在对应引用存在时探测；`.venv` 分别探测默认 workspace 与生效 cwd。
fn probe_venvs(
    app: &AppHandle,
    settings: &ScriptsSettingsBundle,
    bound: Option<&str>,
    cwd: &Path,
) -> prepare::VenvProbes {
    let workspace = settings.default_workspace.trim();
    let global_ref = settings.venv.trim();
    prepare::VenvProbes {
        bound_named: match bound {
            Some(name) if name != ".venv" => PythonEnv::named_venv_python(app, name),
            _ => None,
        },
        bound_workspace: if bound == Some(".venv") && !workspace.is_empty() {
            PythonEnv::venv_python_at(Path::new(workspace))
        } else {
            None
        },
        global: if global_ref.is_empty() {
            None
        } else {
            PythonEnv::named_venv_python(app, global_ref)
        },
        cwd: PythonEnv::venv_python_at(cwd),
    }
}

/// 下次运行前清理孤儿临时脚本（app 崩溃/断电残留）。
async fn cleanup_orphan_run_scripts(run_dir: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(run_dir).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let is_orphan = (name.starts_with("run-") && name.ends_with(".py"))
            || name == prepare::PARAMS_MODULE_FILE;
        if is_orphan {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 注册表是否空闲：登记再注销一次探测，不留痕迹。
    fn is_free(registry: &ScriptRunRegistry) -> bool {
        let probe = Uuid::new_v4();
        let free = registry.try_register(probe).is_some();
        registry.unregister(&probe);
        free
    }

    fn register(registry: &ScriptRunRegistry, run_id: Uuid) -> RunRegistration<'_> {
        registry
            .try_register(run_id)
            .expect("registry must be free before this phase");
        RunRegistration { registry, run_id }
    }

    #[test]
    fn run_registration_releases_on_scope_exit_and_on_panic() {
        let registry = ScriptRunRegistry::default();
        let run_id = Uuid::new_v4();

        // 持有期间保持单飞，作用域正常结束即注销
        let registration = register(&registry, run_id);
        assert!(!is_free(&registry));
        drop(registration);
        assert!(is_free(&registry));

        // panic 展开同样注销
        let unwind = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _registration = register(&registry, run_id);
            panic!("boom");
        }));
        assert!(unwind.is_err());
        assert!(is_free(&registry));
    }

    #[tokio::test]
    async fn run_registration_releases_when_future_is_dropped() {
        // tokio::spawn 要求 'static：注册表交给测试进程，换取在任务里持有引用
        let registry: &'static ScriptRunRegistry =
            Box::leak(Box::new(ScriptRunRegistry::default()));
        let run_id = Uuid::new_v4();
        let _token = registry.try_register(run_id).expect("registry free");
        let (started, started_rx) = tokio::sync::oneshot::channel::<()>();

        let task = tokio::spawn(async move {
            let _registration = RunRegistration { registry, run_id };
            let _ = started.send(());
            std::future::pending::<()>().await;
        });
        started_rx.await.expect("task started");

        assert!(!is_free(registry));
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(is_free(registry));
    }
}
