//! 运行编排 + 并发策略：解析 cwd 与运行时 → 按语言准备临时脚本与参数模块 → 交给 runner
//! 执行 → 落运行历史与输出快照。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::AppHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::domain::{
    LanguageDef, RuntimeDto, ScriptDto, ScriptRunOutput, ScriptRunRecord, ScriptRunRequest,
    ScriptRunResult, ScriptRunStatus,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::filesystem::{
    script_runs_output_dir, scripts_fallback_workspace, scripts_run_dir,
};
use crate::infrastructure::process::process_env;
use crate::repository::script_runs::{NewScriptRun, ScriptRunsRepo};
use crate::services::languages::launch::{self, TempFiles};
use crate::services::languages::params;
use crate::services::languages::LanguageService;
use crate::services::runtimes::{apply_program_env, inspect_program, RuntimeService};

use super::prepare;
use super::runner::{
    spawn_and_stream, OutputSink, RegisterDenied, ScriptRunRegistry, SpawnOptions,
};
use super::{snapshot, validate, ScriptsService};

/// 同时运行的脚本数上限。
pub const MAX_CONCURRENT_RUNS: usize = 4;

/// cwd + 运行时的解析结果（run、终端、格式化共用）。
pub struct ResolvedRunTarget {
    /// 生效工作目录（纯解析，不建目录——目录创建留在调用方）
    pub cwd: PathBuf,
    pub language: LanguageDef,
    /// 实际使用的运行时；语言没有默认运行时又没绑定时为 None，点运行才报错
    pub runtime: Option<RuntimeDto>,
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
    /// 取消某脚本的活动运行（没有在跑为无害空操作）。
    pub fn cancel_run(script_id: i64) {
        ScriptRunRegistry::global().cancel_script(script_id);
    }

    pub async fn run(
        app: &AppHandle,
        db: &Database,
        payload: ScriptRunRequest,
        on_output: Option<OutputSink>,
    ) -> Result<ScriptRunResult, AppError> {
        // 并发策略：同一脚本单飞、总数有上限；registry 原子 check+insert（机制与策略分离）
        let registry = ScriptRunRegistry::global();
        let run_id = Uuid::new_v4();
        let token = registry
            .try_register(run_id, payload.script_id, MAX_CONCURRENT_RUNS)
            .map_err(|denied| match denied {
                RegisterDenied::SameScriptRunning => AppError::ScriptsBusy {
                    message: format!("script {} is already running", payload.script_id),
                },
                RegisterDenied::LimitReached => {
                    AppError::coded("scripts.concurrent_limit", MAX_CONCURRENT_RUNS.to_string())
                }
            })?;
        let _registration = RunRegistration { registry, run_id };

        Self::run_registered(app, db, payload, run_id, token, on_output).await
    }

    /// 某脚本的运行历史，新的在前；`has_output` 表示输出快照文件还在。
    pub fn list_runs(
        app: &AppHandle,
        db: &Database,
        script_id: i64,
    ) -> Result<Vec<ScriptRunRecord>, AppError> {
        let root = script_runs_output_dir(app)?;
        let mut records = db.with_conn(|conn| ScriptRunsRepo::list(conn, script_id))?;
        for record in &mut records {
            record.has_output = record
                .run_id
                .as_deref()
                .is_some_and(|run_id| snapshot::exists(&root, run_id));
        }
        Ok(records)
    }

    /// 某次运行保存的输出快照。
    pub fn run_output(app: &AppHandle, run_id: &str) -> Result<ScriptRunOutput, AppError> {
        snapshot::read(&script_runs_output_dir(app)?, run_id)?
            .ok_or_else(|| AppError::coded("scripts.run_output_missing", run_id))
    }

    pub fn delete_run(app: &AppHandle, db: &Database, id: i64) -> Result<(), AppError> {
        let run_id = db.with_conn(|conn| ScriptRunsRepo::delete(conn, id))?;
        if let Some(run_id) = run_id {
            let _ = snapshot::remove(&script_runs_output_dir(app)?, &run_id);
        }
        Ok(())
    }

    pub fn clear_runs(app: &AppHandle, db: &Database, script_id: i64) -> Result<(), AppError> {
        let run_ids = db.with_conn(|conn| ScriptRunsRepo::clear(conn, script_id))?;
        let root = script_runs_output_dir(app)?;
        for run_id in run_ids {
            let _ = snapshot::remove(&root, &run_id);
        }
        Ok(())
    }

    /// 启动时清理：上次运行遗留的临时文件，以及已经没有对应历史记录的输出快照。
    /// 只在启动时调用——那时没有活动运行，不会误删正在使用的目录。
    pub fn cleanup_leftovers(app: &AppHandle, db: &Database) -> Result<(), AppError> {
        cleanup_run_dir(&scripts_run_dir(app)?).map_err(io_error("clean scripts run dir"))?;
        let live = db.with_conn(ScriptRunsRepo::run_ids)?;
        snapshot::remove_orphans(&script_runs_output_dir(app)?, &live)
            .map_err(io_error("clean run output snapshots"))?;
        Ok(())
    }

    /// 解析 cwd 与运行时：绑定的运行时优先，否则语言的默认运行时。
    /// `fallback_dir`：脚本和全局都没配 workspace 时用的工作目录。
    pub fn resolve_run_target(
        db: &Database,
        script: &ScriptDto,
        fallback_dir: PathBuf,
    ) -> Result<ResolvedRunTarget, AppError> {
        let language = LanguageService::get(db, &script.language_id)?;
        let runtime = RuntimeService::resolve(db, &script.language_id, script.runtime_id)?;
        let settings = Self::get_settings(db)?;
        let cwd = prepare::resolve_cwd(
            script.workspace_path.as_deref(),
            &settings.default_workspace,
            fallback_dir,
        );
        Ok(ResolvedRunTarget {
            cwd,
            language,
            runtime,
        })
    }

    async fn run_registered(
        app: &AppHandle,
        db: &Database,
        payload: ScriptRunRequest,
        run_id: Uuid,
        token: CancellationToken,
        on_output: Option<OutputSink>,
    ) -> Result<ScriptRunResult, AppError> {
        let script = Self::get(db, payload.script_id)?;
        let effective = prepare::effective_params(&script.params_schema, &payload.params);
        validate::validate_run_params(&script.params_schema, &effective)?;
        let settings = Self::get_settings(db)?;
        let projected =
            prepare::project_params(&script.params_schema, &effective, &settings.env_prefix);

        // 每次运行一个独立目录：参数模块是固定文件名，平铺时并发的运行会互相覆盖
        let run_dir = scripts_run_dir(app)?.join(format!("run-{run_id}"));
        let target = Self::resolve_run_target(db, &script, scripts_fallback_workspace(app)?)?;
        let language = &target.language;
        let runtime = target
            .runtime
            .as_ref()
            .ok_or_else(|| AppError::coded("scripts.runtime_missing", &language.label))?;
        let cwd = target.cwd.clone();
        tokio::fs::create_dir_all(&cwd)
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("create workspace cwd: {e}"),
            })?;
        tracing::info!(
            "[scripts.run] script=\"{}\" language={} runtime=\"{}\" program={}",
            script.name,
            language.id,
            runtime.name,
            runtime.program
        );

        tokio::fs::create_dir_all(&run_dir)
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("create scripts run dir: {e}"),
            })?;
        // 参数模块（语言有生成器时）：schema → 本次运行的参数对象，脚本同目录一行引入
        let module_src = params::render(
            language.params_module,
            &script.params_schema,
            &effective,
            &settings.env_prefix,
        );
        let script_file = format!("run-{run_id}.{}", language.extension);
        let files = TempFiles::write(
            &run_dir,
            language,
            &script_file,
            &script.body,
            module_src.as_deref(),
        )
        .await?;

        let mut env =
            prepare::merge_env(process_env(), &settings.env, &script.env, &projected.envs);
        launch::apply_env_defaults(language, &mut env, &run_dir);
        apply_program_env(&mut env, &inspect_program(&runtime.program));
        let plan = launch::build_plan(
            language,
            &runtime.program,
            &runtime.args,
            files.path(),
            &projected.args,
        );
        let command = launch::display_command(
            language,
            &runtime.program,
            &runtime.args,
            &script.name,
            &projected.args,
        );

        let timeout_ms = script.timeout_ms.unwrap_or(settings.timeout_ms);
        let run_started = Instant::now();
        let spawned = spawn_and_stream(
            SpawnOptions {
                program: plan.program,
                args: plan.args,
                raw_arg: plan.raw_arg,
                cwd,
                env,
                stdin_json: Value::Object(projected.stdin),
                timeout: Duration::from_millis(timeout_ms as u64),
                on_output,
            },
            token,
        )
        .await;
        // 进程没起来记在这条运行时上：设置页一眼看得出哪个坏了。脚本正常结束（exit 0）
        // 才算可用；非 0 退出不动健康记录——那是脚本自己的错，不代表运行时坏了
        if let Err(err) = &spawned {
            RuntimeService::note_run(Some(app), db, runtime.id, Err(err));
        }
        let outcome = match spawned {
            Ok(outcome) => outcome,
            // spawn 失败同样要清掉这次的运行目录
            Err(err) => {
                drop(files);
                remove_run_dir(&run_dir).await;
                return Err(err);
            }
        };
        if outcome.spawned && outcome.status == ScriptRunStatus::Completed {
            RuntimeService::note_run(Some(app), db, runtime.id, Ok(()));
        }
        drop(files);
        remove_run_dir(&run_dir).await;
        let duration_ms = u64::try_from(run_started.elapsed().as_millis()).unwrap_or(u64::MAX);

        let output = ScriptRunOutput {
            stdout: outcome.stdout,
            stderr: outcome.stderr,
            stdout_truncation: outcome.stdout_truncation,
            stderr_truncation: outcome.stderr_truncation,
        };

        tracing::info!(
            "[scripts.run] finished: script=\"{}\" exit={:?} status={} stdout_bytes={} stderr_bytes={} elapsed={}ms",
            script.name,
            outcome.exit_code,
            outcome.status.as_str(),
            output.stdout.len(),
            output.stderr.len(),
            duration_ms
        );

        // 历史与输出快照只是辅助信息：进程没起来的（取消先于启动）不记，写失败也不影响结果返回
        if outcome.spawned {
            if settings.save_output {
                if let Err(err) =
                    snapshot::write(&script_runs_output_dir(app)?, &run_id.to_string(), &output)
                {
                    tracing::warn!("[scripts.run] save run output failed: {err}");
                }
            }
            let record = NewScriptRun {
                run_id: Some(run_id.to_string()),
                duration_ms,
                status: outcome.status,
                exit_code: outcome.exit_code,
                runtime_ref: Some(runtime.name.clone()),
                command: command.clone(),
                params: prepare::recorded_params(&script.params_schema, &effective),
            };
            if let Err(err) = db.with_conn(|conn| ScriptRunsRepo::insert(conn, script.id, &record))
            {
                tracing::warn!("[scripts.run] save run record failed: {err}");
            }
        }

        Ok(ScriptRunResult {
            run_id: run_id.to_string(),
            exit_code: outcome.exit_code,
            status: outcome.status,
            duration_ms,
            stdout: output.stdout,
            stderr: output.stderr,
            stdout_truncation: output.stdout_truncation,
            stderr_truncation: output.stderr_truncation,
            command,
        })
    }
}

/// 运行结束清掉这次的独立目录（脚本、参数模块、解释器生成的 `__pycache__` 都在里面）。
/// remove_dir_all 而不是 remove_dir：Python 导入参数模块后目录里有子目录。
/// 失败只记 warn，不影响运行结果，启动时的 cleanup_leftovers 还会兜底。
async fn remove_run_dir(run_dir: &Path) {
    if let Err(error) = tokio::fs::remove_dir_all(run_dir).await {
        tracing::warn!("[scripts.run] clean run dir failed: {error}");
    }
}

/// 清理临时目录里的遗留：`run-*` 是每次运行的独立目录（旧版本是同前缀的平铺文件），
/// `probe-*` 是运行时探测文件，`onlytool_params.*` 是旧版本平铺的参数模块。其余不动。
fn cleanup_run_dir(run_dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(run_dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let is_leftover = name.starts_with("run-")
            || name.starts_with("probe-")
            || name.starts_with(launch::PARAMS_MODULE_BASE);
        if !is_leftover {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
    Ok(())
}

fn io_error(what: &'static str) -> impl Fn(std::io::Error) -> AppError {
    move |e| AppError::InternalError {
        message: format!("{what}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use windows_sys::Win32::Globalization::{GetACP, GetOEMCP, WideCharToMultiByte};

    const SCRIPT: i64 = 7;

    /// 这个脚本此刻能否登记：登记再注销一次，不留痕迹。
    fn can_register(registry: &ScriptRunRegistry) -> bool {
        let probe = Uuid::new_v4();
        let ok = registry.try_register(probe, SCRIPT, usize::MAX).is_ok();
        registry.unregister(&probe);
        ok
    }

    fn register(registry: &ScriptRunRegistry, run_id: Uuid) -> RunRegistration<'_> {
        registry
            .try_register(run_id, SCRIPT, usize::MAX)
            .expect("registry must be free before this phase");
        RunRegistration { registry, run_id }
    }

    #[test]
    fn run_registration_releases_on_scope_exit_and_on_panic() {
        let registry = ScriptRunRegistry::default();
        let run_id = Uuid::new_v4();

        // 持有期间同一脚本不能再登记，作用域正常结束即注销
        let registration = register(&registry, run_id);
        assert!(!can_register(&registry));
        drop(registration);
        assert!(can_register(&registry));

        // panic 展开同样注销
        let unwind = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _registration = register(&registry, run_id);
            panic!("boom");
        }));
        assert!(unwind.is_err());
        assert!(can_register(&registry));
    }

    #[tokio::test]
    async fn run_registration_releases_when_future_is_dropped() {
        // tokio::spawn 要求 'static：注册表交给测试进程，换取在任务里持有引用
        let registry: &'static ScriptRunRegistry =
            Box::leak(Box::new(ScriptRunRegistry::default()));
        let run_id = Uuid::new_v4();
        let _token = registry
            .try_register(run_id, SCRIPT, usize::MAX)
            .expect("registry free");
        let (started, started_rx) = tokio::sync::oneshot::channel::<()>();

        let task = tokio::spawn(async move {
            let _registration = RunRegistration { registry, run_id };
            let _ = started.send(());
            std::future::pending::<()>().await;
        });
        started_rx.await.expect("task started");

        assert!(!can_register(registry));
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(can_register(registry));
    }

    #[test]
    fn cleanup_removes_run_dirs_probes_and_modules_but_nothing_else() {
        use crate::test_support::TempDir;

        let dir = TempDir::new("orphans");
        for name in [
            "run-abc.py",
            "probe-def.lua",
            "onlytool_params.py",
            "onlytool_params.cmd",
            "notes.txt",
        ] {
            std::fs::write(dir.path().join(name), b"x").expect("write");
        }
        // 每次运行的独立目录：连同里面的临时脚本与参数模块一起删
        let run_dir = dir.path().join("run-0f3f");
        std::fs::create_dir_all(&run_dir).expect("run dir");
        std::fs::write(run_dir.join("run-0f3f.py"), b"x").expect("write in run dir");
        std::fs::write(run_dir.join("onlytool_params.py"), b"x").expect("module in run dir");
        std::fs::create_dir_all(dir.path().join("default-workspace")).expect("workspace dir");
        std::fs::write(
            dir.path().join("default-workspace").join("run-x.py"),
            b"keep",
        )
        .expect("write inside workspace");

        cleanup_run_dir(dir.path()).expect("cleanup");

        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            vec!["default-workspace".to_string(), "notes.txt".to_string()]
        );
        assert!(dir
            .path()
            .join("default-workspace")
            .join("run-x.py")
            .is_file());
    }

    // ---- 真实启动：落文件、参数模块、拼命令一路走到底。机器上没装的解释器自动跳过 ----

    use crate::domain::{
        split_args, ScriptParamDef, ScriptParamPassAs, ScriptParamType, ScriptRunStatus,
    };
    use crate::infrastructure::process::{first_on_path, git_bash};
    use crate::services::scripts::runner::RunOutcome;
    use crate::test_support::TempDir;
    use std::collections::HashMap;

    /// 测试用的程序在不在：带路径的看文件；裸名字在 PATH 上找（不 spawn）。
    fn usable(program: &str) -> bool {
        if program.contains(['/', '\\']) {
            return Path::new(program).is_file();
        }
        [program.to_string(), format!("{program}.exe")]
            .into_iter()
            .any(|name| first_on_path(&name).is_some())
    }

    fn built_in(id: &str) -> LanguageDef {
        crate::domain::built_in_languages()
            .into_iter()
            .find(|def| def.id == id)
            .expect("built-in language")
    }

    /// PATH 上的 `python` 可能只是版本管理器的垫片（mise 的 shims），没有本地配置时从哪个目录起都
    /// 失败。mise 真正安装的解释器优先，没有再退回 PATH 上的。
    fn python_program() -> String {
        let installs = std::env::var_os("LOCALAPPDATA").map(|base| {
            PathBuf::from(base)
                .join("mise")
                .join("installs")
                .join("python")
        });
        let real = installs
            .filter(|dir| dir.is_dir())
            .and_then(|dir| std::fs::read_dir(dir).ok())
            .and_then(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.path().join("python.exe"))
                    .find(|python| python.is_file())
            });
        real.map(|python| python.to_string_lossy().into_owned())
            .unwrap_or_else(|| "python".to_string())
    }

    /// 内置语言在这台机器上的程序，取法与迁移建默认运行时时一致（Python 见 `python_program`）。
    /// PowerShell 装了 7 的话两个版本都在列：它们读无 BOM 文件的行为不同。
    fn programs() -> Vec<(&'static str, String)> {
        let bash = git_bash()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut programs = vec![("python", python_program())];
        if let Some(pwsh) = first_on_path("pwsh.exe") {
            programs.push(("powershell", pwsh.to_string_lossy().into_owned()));
        }
        programs.extend([
            ("powershell", "powershell.exe".to_string()),
            ("batch", "cmd.exe".to_string()),
            ("bash", bash),
            ("javascript", "node".to_string()),
            ("lua", "lua".to_string()),
            ("ruby", "ruby".to_string()),
            ("php", "php".to_string()),
            ("perl", "perl".to_string()),
            ("r", "Rscript".to_string()),
        ]);
        programs
    }

    /// 某种语言在这台机器上装了的程序；没装返回空，调用方跳过。
    fn usable_programs(id: &str) -> Vec<String> {
        programs()
            .into_iter()
            .filter(|(lang, _)| *lang == id)
            .map(|(_, program)| program)
            .filter(|program| usable(program))
            .collect()
    }

    /// 脚本路径里的中文不依赖系统代码页的语言（走 Unicode 接口找文件）
    const UNICODE_PATH: [&str; 5] = ["python", "powershell", "javascript", "batch", "bash"];
    /// 输出里的中文不依赖系统代码页的语言（直接输出 UTF-8 字节）
    const UTF8_OUTPUT: [&str; 4] = ["python", "javascript", "batch", "bash"];

    /// 这个代码页能不能原样写出这段文字。按系统代码页走的程序，写不了的文字要么被换成 `?`
    /// （PowerShell 输出中文），要么连文件都打不开（Ruby 找中文路径下的脚本）：
    /// 中文系统（GBK）写得了中文，英文系统（437 / 1252）写不了
    #[cfg(windows)]
    fn encodes(code_page: u32, text: &str) -> bool {
        if code_page == 65001 {
            return true;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut out = [0u8; 64];
        let mut used_default: i32 = 0;
        let written = unsafe {
            WideCharToMultiByte(
                code_page,
                0,
                units.as_ptr(),
                units.len() as i32,
                out.as_mut_ptr(),
                out.len() as i32,
                std::ptr::null(),
                &mut used_default,
            )
        };
        written > 0 && used_default == 0
    }

    #[cfg(windows)]
    #[test]
    fn code_page_encodability_asks_the_system() {
        assert!(encodes(936, "中文 'q'"));
        assert!(!encodes(437, "中文 'q'"));
        assert!(encodes(65001, "中文 'q'"));
    }

    /// 与 run_registered 同一条路：落文件（可带参数模块）、补语言 env、拼命令、交给执行内核。
    /// 脚本目录名带空格和中文，cwd 另放一个目录——和真实运行一样，脚本不在工作目录里。
    #[cfg(windows)]
    async fn real_run(
        def: &LanguageDef,
        program: &str,
        body: &str,
        module_src: Option<&str>,
        args: &[String],
    ) -> RunOutcome {
        let root = TempDir::new("real-run");
        // 按系统代码页找脚本的语言，在编不了中文的系统上打不开中文目录，退回只有空格的目录
        let ansi_cjk = encodes(unsafe { GetACP() }, "中文");
        let dir = if ansi_cjk || UNICODE_PATH.contains(&def.id.as_str()) {
            "run dir 中文"
        } else {
            "run dir"
        };
        let run_dir = root.path().join(dir);
        let cwd = root.path().join("workspace");
        tokio::fs::create_dir_all(&run_dir)
            .await
            .expect("create run dir");
        tokio::fs::create_dir_all(&cwd).await.expect("create cwd");

        let files = TempFiles::write(
            &run_dir,
            def,
            &launch::temp_file_name(def, "run"),
            body,
            module_src,
        )
        .await
        .expect("write temp files");
        let prefix_args =
            split_args(&def.default_args).expect("built-in default args are balanced");
        let plan = launch::build_plan(def, program, &prefix_args, files.path(), args);
        let mut env = process_env();
        launch::apply_env_defaults(def, &mut env, &run_dir);
        let outcome = spawn_and_stream(
            SpawnOptions {
                program: plan.program,
                args: plan.args,
                raw_arg: plan.raw_arg,
                cwd,
                env,
                stdin_json: serde_json::json!({}),
                timeout: Duration::from_secs(60),
                on_output: None,
            },
            CancellationToken::new(),
        )
        .await;
        drop(files);
        outcome.expect("spawn")
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn real_launch_runs_each_builtin_probe() {
        for id in ["python", "powershell", "batch", "bash", "javascript", "lua"] {
            let installed = usable_programs(id);
            if installed.is_empty() {
                eprintln!("skip {id}: not installed");
                continue;
            }
            let def = built_in(id);
            for program in installed {
                let out = real_run(&def, &program, &def.probe, None, &[]).await;
                assert_eq!(
                    out.status,
                    ScriptRunStatus::Completed,
                    "{id} ({program}): stdout {:?} stderr {:?}",
                    out.stdout,
                    out.stderr
                );
                assert!(!out.stdout.trim().is_empty(), "{id} printed no version");
            }
        }
    }

    fn def(key: &str, param_type: ScriptParamType) -> ScriptParamDef {
        ScriptParamDef {
            key: key.into(),
            label: key.into(),
            param_type,
            required: false,
            default_value: None,
            options: Vec::new(),
            path_mode: None,
            pass_as: ScriptParamPassAs::Env,
            description: None,
            min: None,
            max: None,
            step: None,
        }
    }

    /// 各语言都引入自己那份参数模块，把值按同一顺序打出来：
    /// 整数、小数、布尔、留空的下拉、带中文和单引号的字符串、恰好是关键字的名字。
    #[cfg(windows)]
    #[tokio::test]
    async fn real_launch_params_modules_carry_typed_values() {
        let mut choice = def("choice", ScriptParamType::Select);
        choice.options = vec!["a".into(), "b".into()];
        let schema = [
            def("name", ScriptParamType::String),
            def("count", ScriptParamType::Number),
            def("ratio", ScriptParamType::Number),
            def("debug", ScriptParamType::Boolean),
            choice,
            def("end", ScriptParamType::String),
        ];
        let effective = HashMap::from([
            ("name".to_string(), "中文 'q'".to_string()),
            ("count".to_string(), "42".to_string()),
            ("ratio".to_string(), "2.5".to_string()),
            ("debug".to_string(), "true".to_string()),
            ("end".to_string(), "x".to_string()),
        ]);

        let bodies: [(&str, &str, &str); 10] = [
            (
                "python",
                r#"from onlytool_params import params
print(type(params.count).__name__, params.count, params.ratio, params.debug, params.choice, params.name, params.end, sep="|")"#,
                "int|42|2.5|True|None|中文 'q'|x",
            ),
            (
                "powershell",
                r#". "$PSScriptRoot\onlytool_params.ps1"
"{0}|{1}|{2}|{3}|{4}|{5}|{6}" -f $params.count.GetType().Name, $params.count, $params.ratio, $params.debug, $params.choice, $params.name, $params.end"#,
                "Int32|42|2.5|True||中文 'q'|x",
            ),
            (
                "javascript",
                r#"const params = require("./onlytool_params");
console.log([typeof params.count, params.count, params.ratio, params.debug, params.choice, params.name, params.end].join("|"));"#,
                "number|42|2.5|true||中文 'q'|x",
            ),
            (
                "bash",
                r#"source "$(dirname "$0")/onlytool_params.sh"
printf '%s|%s|%s|%s|%s|%s\n' "${params[count]}" "${params[ratio]}" "${params[debug]}" "${params[choice]}" "${params[name]}" "${params[end]}""#,
                "42|2.5|true||中文 'q'|x",
            ),
            (
                "batch",
                r#"@call "%~dp0onlytool_params.cmd"
@echo [%PARAM_count%][%PARAM_ratio%][%PARAM_debug%][%PARAM_choice%][%PARAM_name%][%PARAM_end%]"#,
                "[42][2.5][true][][中文 'q'][x]",
            ),
            (
                "lua",
                r#"local params = require("onlytool_params")
print(type(params.count) .. "|" .. params.count .. "|" .. params.ratio .. "|" .. tostring(params.debug) .. "|" .. tostring(params.choice) .. "|" .. params.name .. "|" .. params["end"])"#,
                "number|42|2.5|true|nil|中文 'q'|x",
            ),
            (
                "ruby",
                "require_relative \"onlytool_params\"\nprint(\"#{PARAMS[:count].class}|#{PARAMS[:count]}|#{PARAMS[:ratio]}|#{PARAMS[:debug]}|#{PARAMS[:choice].inspect}|#{PARAMS[:name]}|#{PARAMS[:end]}\")",
                "Integer|42|2.5|true|nil|中文 'q'|x",
            ),
            (
                "php",
                "<?php\n$params = require __DIR__ . '/onlytool_params.php';\necho gettype($params['count']), '|', $params['count'], '|', $params['ratio'], '|', var_export($params['debug'], true), '|', var_export($params['choice'], true), '|', $params['name'], '|', $params['end'];",
                "integer|42|2.5|true|NULL|中文 'q'|x",
            ),
            (
                "perl",
                r#"my $params = do $ENV{ONLYTOOL_PARAMS};
print ref($params->{count}), "|", $params->{count}, "|", $params->{ratio}, "|", ($params->{debug} ? "true" : "false"), "|", (defined $params->{choice} ? $params->{choice} : "undef"), "|", $params->{name}, "|", $params->{end};"#,
                "|42|2.5|true|undef|中文 'q'|x",
            ),
            (
                "r",
                r#"source(Sys.getenv("ONLYTOOL_PARAMS"))
cat(class(params$count), "|", params$count, "|", params$ratio, "|", params$debug, "|", params$choice, "|", params$name, "|", params$end, "\n", sep = "")"#,
                "numeric|42|2.5|TRUE||中文 'q'|x",
            ),
        ];

        // 输出要走系统代码页的语言（PowerShell、Ruby），在写不了中文的系统上字符串样例换成 ASCII，
        // 其余断言不变
        let cjk = encodes(unsafe { GetOEMCP() }, "中文");

        for (id, body, expected) in bodies {
            let installed = usable_programs(id);
            if installed.is_empty() {
                eprintln!("skip {id}: not installed");
                continue;
            }
            let def = built_in(id);
            let name = if cjk || UTF8_OUTPUT.contains(&id) {
                "中文 'q'"
            } else {
                "ascii 'q'"
            };
            let mut values = effective.clone();
            values.insert("name".to_string(), name.to_string());
            let module = params::render(def.params_module, &schema, &values, "PARAM_")
                .unwrap_or_else(|| panic!("{} has no params module generator", def.id));
            for program in installed {
                let out = real_run(&def, &program, body, Some(&module), &[]).await;
                assert_eq!(
                    out.status,
                    ScriptRunStatus::Completed,
                    "{id} ({program}): module:\n{module}\nstdout {:?} stderr {:?}",
                    out.stdout,
                    out.stderr
                );
                assert_eq!(
                    out.stdout.trim(),
                    expected.replace("中文 'q'", name),
                    "{id} ({program})"
                );
            }
        }
    }

    /// 动态参数：带空格的值在两种启动方式下都要完整到达，argv 通道按 argv 转义，命令行通道靠引号。
    #[cfg(windows)]
    #[tokio::test]
    async fn real_launch_passes_dynamic_args_intact() {
        let args = ["a b".to_string(), "--k".to_string(), String::new()];
        let cases = [
            (
                "python",
                "import sys; print(sys.argv[1:])",
                "['a b', '--k', '']",
            ),
            ("batch", "@echo [%1][%2][%3]", r#"["a b"][--k][""]"#),
        ];
        for (id, body, expected) in cases {
            let Some(program) = usable_programs(id).into_iter().next() else {
                eprintln!("skip {id}: not installed");
                continue;
            };
            let out = real_run(&built_in(id), &program, body, None, &args).await;
            assert_eq!(
                out.status,
                ScriptRunStatus::Completed,
                "{id} ({program}): stdout {:?} stderr {:?}",
                out.stdout,
                out.stderr
            );
            assert_eq!(out.stdout.trim(), expected, "{id} ({program})");
        }
    }
}
