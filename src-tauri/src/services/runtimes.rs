//! 运行时：增删改查、设默认、测试与健康记录、检测已安装的程序，以及程序带来的环境注入。
//! 依赖语言层：探测用语言的落文件与拼命令，走和真实运行一样的路径。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::domain::{
    program_key, same_program, split_args, AppEvent, DetectedProgram, DetectedSave, LanguageDef,
    RuntimeDto, RuntimeSave,
};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::events;
use crate::infrastructure::filesystem::scripts_run_dir;
use crate::infrastructure::process::{
    capture_once, decode_output, default_env, first_on_path, git_bash, prepend_path, process_env,
    CaptureError,
};
use crate::repository::languages::LanguagesRepo;
use crate::repository::runtimes::RuntimesRepo;
use crate::services::languages::launch::{self, TempFiles};
use crate::services::languages::LanguageService;
use crate::state::AppState;

/// 探测超时：解释器冷启动绰绰有余。
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
/// 返回给界面的文字上限（版本行、错误尾部）。错误尾部要装下 mise 垫片的完整报错
/// （「系统找不到指定的路径」在中间，「Run with --verbose」只是结尾）。
const PROBE_TEXT_CHARS: usize = 400;
const MAX_ARGS: usize = 32;
/// 运行时名称的长度上限，与 `validate` 一致
const MAX_NAME_CHARS: usize = 64;

pub struct RuntimeService;

/// 程序带来的环境事实。
#[derive(Debug, PartialEq, Eq)]
pub struct ProgramEnv {
    /// 程序所在目录；程序是裸名字（靠 PATH 解析）时为 None
    pub dir: Option<PathBuf>,
    /// 程序在 venv 里（上一级目录有 `pyvenv.cfg`）时的 venv 根目录
    pub venv_root: Option<PathBuf>,
}

pub fn inspect_program(program: &str) -> ProgramEnv {
    let dir = Path::new(program)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf);
    let venv_root = dir
        .as_deref()
        .and_then(Path::parent)
        .filter(|root| root.join("pyvenv.cfg").is_file())
        .map(Path::to_path_buf);
    ProgramEnv { dir, venv_root }
}

/// 运行路径的环境注入：程序目录前插 PATH；venv 里再补 `VIRTUAL_ENV`（已显式设置则不覆盖）。
/// 不注入 `PYTHONUTF8`：它会改变 Python 读文件的默认编码。
pub fn apply_program_env(env: &mut HashMap<String, String>, info: &ProgramEnv) {
    if let Some(dir) = &info.dir {
        prepend_path(env, dir);
    }
    if let Some(root) = &info.venv_root {
        default_env(env, "VIRTUAL_ENV", &root.to_string_lossy());
    }
}

impl RuntimeService {
    pub fn list(db: &Database) -> Result<Vec<RuntimeDto>, AppError> {
        db.with_conn(RuntimesRepo::list)
    }

    pub fn get(db: &Database, id: i64) -> Result<RuntimeDto, AppError> {
        db.with_conn(|conn| RuntimesRepo::get(conn, id))?
            .ok_or_else(|| AppError::coded("scripts.runtime_not_found", id.to_string()))
    }

    pub fn create(db: &Database, payload: RuntimeSave) -> Result<RuntimeDto, AppError> {
        let (name, program, args) = validate(&payload)?;
        LanguageService::get(db, &payload.language_id)?;
        db.with_tx(|conn| {
            let created = RuntimesRepo::insert(conn, &name, &payload.language_id, &program, &args)?;
            if payload.is_default {
                RuntimesRepo::set_default(conn, &payload.language_id, Some(created))?;
            }
            RuntimesRepo::get(conn, created)?.ok_or_else(|| AppError::InternalError {
                message: "runtime vanished right after insert".into(),
            })
        })
    }

    /// 语言不可改；`isDefault` 就是保存后的默认状态（取消勾选即取消默认）。
    pub fn update(db: &Database, id: i64, payload: RuntimeSave) -> Result<RuntimeDto, AppError> {
        let (name, program, args) = validate(&payload)?;
        db.with_tx(|conn| {
            let existing = RuntimesRepo::get(conn, id)?
                .ok_or_else(|| AppError::coded("scripts.runtime_not_found", id.to_string()))?;
            if existing.language_id != payload.language_id {
                return Err(AppError::coded(
                    "scripts.runtime_language_mismatch",
                    &payload.language_id,
                ));
            }
            RuntimesRepo::update(conn, id, &name, &program, &args)?;
            if payload.is_default {
                RuntimesRepo::set_default(conn, &existing.language_id, Some(id))?;
            } else if existing.is_default {
                RuntimesRepo::set_default(conn, &existing.language_id, None)?;
            }
            RuntimesRepo::get(conn, id)?.ok_or_else(|| AppError::InternalError {
                message: "runtime vanished right after update".into(),
            })
        })
    }

    pub fn set_default(db: &Database, id: i64) -> Result<RuntimeDto, AppError> {
        db.with_tx(|conn| {
            let existing = RuntimesRepo::get(conn, id)?
                .ok_or_else(|| AppError::coded("scripts.runtime_not_found", id.to_string()))?;
            RuntimesRepo::set_default(conn, &existing.language_id, Some(id))?;
            RuntimesRepo::get(conn, id)?.ok_or_else(|| AppError::InternalError {
                message: "runtime vanished right after update".into(),
            })
        })
    }

    /// 删除。被脚本绑定时拒绝并列出脚本；是默认运行时也可以删（由界面确认），
    /// 删掉后跟随默认的脚本要等设了新的默认才能跑。
    pub fn delete(db: &Database, id: i64) -> Result<(), AppError> {
        db.with_tx(|conn| {
            if RuntimesRepo::get(conn, id)?.is_none() {
                return Err(AppError::coded("scripts.runtime_not_found", id.to_string()));
            }
            let bound = RuntimesRepo::bound_script_names(conn, id)?;
            if !bound.is_empty() {
                return Err(AppError::coded("scripts.runtime_bound", bound.join(", ")));
            }
            RuntimesRepo::delete(conn, id)
        })
    }

    /// 脚本实际使用的运行时：绑定的优先，否则语言的默认。都没有返回 None，由调用方报
    /// `scripts.runtime_missing`。
    pub fn resolve(
        db: &Database,
        language_id: &str,
        runtime_id: Option<i64>,
    ) -> Result<Option<RuntimeDto>, AppError> {
        db.with_conn(|conn| match runtime_id {
            Some(id) => RuntimesRepo::get(conn, id)?
                .map(Some)
                .ok_or_else(|| AppError::coded("scripts.runtime_not_found", id.to_string())),
            None => Ok(RuntimesRepo::default_for(conn, language_id)?),
        })
    }

    /// 「测试」：用语言的探测脚本走一遍真实启动路径，返回版本文字（stdout 最后一行非空输出）。
    /// 临时文件用 `probe-` 前缀，与运行用的 `run-` 文件区分；不写参数模块。
    pub async fn probe(
        app: &AppHandle,
        db: &Database,
        language_id: &str,
        program: &str,
        args: &[String],
    ) -> Result<String, AppError> {
        let language = LanguageService::get(db, language_id)?;
        let run_dir = scripts_run_dir(app)?;
        tokio::fs::create_dir_all(&run_dir)
            .await
            .map_err(|e| AppError::InternalError {
                message: format!("create scripts run dir: {e}"),
            })?;
        let files = TempFiles::write(
            &run_dir,
            &language,
            &launch::temp_file_name(&language, "probe"),
            &language.probe,
            None,
        )
        .await?;
        let plan = launch::build_plan(&language, program, args, files.path(), &[]);

        let mut cmd = tokio::process::Command::new(&plan.program);
        cmd.args(&plan.args).current_dir(&run_dir);
        #[cfg(windows)]
        if let Some(raw) = &plan.raw_arg {
            cmd.raw_arg(raw);
        }
        let mut env = process_env();
        launch::apply_env_defaults(&language, &mut env, &run_dir);
        apply_program_env(&mut env, &inspect_program(program));
        cmd.env_clear();
        for (key, value) in &env {
            cmd.env(key, value);
        }

        let unusable = |detail: String| AppError::coded("scripts.runtime_unusable", detail);
        let out = capture_once(cmd, None, PROBE_TIMEOUT)
            .await
            .map_err(|e| match e {
                CaptureError::Spawn(e) => unusable(format!("{program}: {e}")),
                CaptureError::Wait(e) => unusable(format!("{program}: wait failed: {e}")),
                CaptureError::Timeout => unusable(format!(
                    "{program} timed out ({}s)",
                    PROBE_TIMEOUT.as_secs()
                )),
            })?;
        drop(files);
        if !out.status.success() {
            let raw = if out.stderr.is_empty() {
                &out.stdout
            } else {
                &out.stderr
            };
            return Err(unusable(format!(
                "exit {}: {}",
                out.status.code().unwrap_or(-1),
                tail(&decode_output(raw))
            )));
        }
        Ok(tail(&decode_output(&out.stdout)))
    }

    /// 「测试」并把结果记在这条运行时上。`runtime_id` 为空说明测的是表单里还没保存的值，不记。
    pub async fn test(
        app: &AppHandle,
        db: &Database,
        runtime_id: Option<i64>,
        language_id: &str,
        program: &str,
        args: &[String],
    ) -> Result<String, AppError> {
        let result = Self::probe(app, db, language_id, program, args).await;
        if let Some(id) = runtime_id {
            match &result {
                Ok(version) => Self::record(Some(app), db, id, true, Some(version)),
                Err(AppError::Coded {
                    code: "scripts.runtime_unusable",
                    message,
                }) => Self::record(Some(app), db, id, false, Some(message)),
                // 语言不存在这类错不是这条运行时的问题，不记
                Err(_) => {}
            }
        }
        result
    }

    /// 真实运行之后记一笔：进程没起来算不可用；脚本正常结束（exit 0）算可用；
    /// 非 0 退出不动健康记录——那是脚本自己的错，不代表运行时坏了。可用时保留上次的
    /// 说明（真实运行拿不到版本）。
    pub fn note_run(
        app: Option<&AppHandle>,
        db: &Database,
        runtime_id: i64,
        result: Result<(), &AppError>,
    ) {
        match result {
            Ok(()) => Self::record(app, db, runtime_id, true, None),
            Err(AppError::Coded {
                code: "scripts.runtime_spawn_failed",
                message,
            }) => Self::record(app, db, runtime_id, false, Some(message)),
            Err(_) => {}
        }
    }

    /// 健康记录只是辅助信息：写不进去不影响调用方拿到的结果。
    fn record(app: Option<&AppHandle>, db: &Database, id: i64, ok: bool, detail: Option<&str>) {
        if let Err(err) = db.with_conn(|conn| RuntimesRepo::record_check(conn, id, ok, detail)) {
            tracing::warn!("[runtimes] record check failed: {err}");
            return;
        }
        emit_runtimes_changed(app);
    }

    /// 在这台机器上找各语言的可执行文件，每个都用语言的探测脚本试一遍。已经登记的程序
    /// 也列出来（带上运行时 id），界面好标「已登记」。
    pub async fn detect(app: &AppHandle, db: &Database) -> Result<Vec<DetectedProgram>, AppError> {
        let languages = LanguageService::list(db)?;
        let runtimes = Self::list(db)?;
        // Python 启动器知道各安装的真实路径，PATH 上的 py 反而会按 shebang 找回垫片
        let py_installs = py_launcher_installs().await;
        let mut targets = Vec::new();
        for language in &languages {
            let args = split_args(&language.default_args)?;
            let extra: &[String] = if language.id == "python" {
                &py_installs
            } else {
                &[]
            };
            for program in resolve_candidates(language, extra) {
                targets.push((language.clone(), program, args.clone()));
            }
        }
        let mut probes = Vec::with_capacity(targets.len());
        for (language, program, args) in targets {
            let app = app.clone();
            probes.push(tokio::spawn(async move {
                let state = app.state::<AppState>();
                let version =
                    RuntimeService::probe(&app, &state.db, &language.id, &program, &args).await;
                (language.id, program, version)
            }));
        }

        let mut found = Vec::new();
        for probe in probes {
            let (language_id, program, version) =
                probe.await.map_err(|e| AppError::InternalError {
                    message: format!("detect task failed: {e}"),
                })?;
            let registered = runtimes
                .iter()
                .find(|rt| rt.language_id == language_id && is_same_program(rt, &program))
                .map(|rt| rt.id);
            let error = match &version {
                Err(AppError::Coded {
                    code: "scripts.runtime_unusable",
                    message,
                }) => Some(message.clone()),
                _ => None,
            };
            found.push(DetectedProgram {
                language_id,
                program,
                version: version.as_ref().ok().cloned().unwrap_or_default(),
                error,
                runtime_id: registered,
            });
        }
        Ok(found)
    }

    /// 把检测到的程序登记成运行时：名称取「语言名 版本」，前缀参数用语言默认值。
    /// 这种语言没有默认运行时、或者默认的已经标记为不可用时，新登记的设为默认。
    pub fn register_detected(
        app: Option<&AppHandle>,
        db: &Database,
        items: &[DetectedSave],
    ) -> Result<Vec<RuntimeDto>, AppError> {
        let created = db.with_tx(|conn| {
            let existing = RuntimesRepo::list(conn)?;
            let mut created: Vec<RuntimeDto> = Vec::new();
            for item in items {
                // 同一个程序已经登记过就跳过，勾了也不重复建
                let is_same = |rt: &RuntimeDto| {
                    rt.language_id == item.language_id && is_same_program(rt, &item.program)
                };
                if existing.iter().any(&is_same) || created.iter().any(&is_same) {
                    continue;
                }
                let language = LanguagesRepo::get(conn, &item.language_id)?.ok_or_else(|| {
                    AppError::coded("scripts.language_not_found", &item.language_id)
                })?;
                let version = item.version.trim();
                // 版本文字自带语言名的（Lua 5.4、R version 4.4.1）不重复写
                let named = version
                    .get(..language.label.len())
                    .filter(|head| head.eq_ignore_ascii_case(&language.label))
                    .map(|_| &version[language.label.len()..])
                    .is_some_and(|rest| rest.starts_with(|c: char| !c.is_alphabetic()));
                let wanted = if version.is_empty() {
                    language.label.clone()
                } else if named {
                    version.to_string()
                } else {
                    format!("{} {}", language.label, version)
                };
                let wanted: String = wanted.chars().take(MAX_NAME_CHARS).collect();
                let args = split_args(&language.default_args)?;
                let id = RuntimesRepo::insert(
                    conn,
                    &RuntimesRepo::unique_name(conn, &wanted)?,
                    &language.id,
                    &item.program,
                    &args,
                )?;
                // 检测时刚探测通过：结果直接落到新运行时上，列表里立刻看得到
                if !version.is_empty() {
                    RuntimesRepo::record_check(conn, id, true, Some(version))?;
                }
                let default = RuntimesRepo::default_for(conn, &language.id)?;
                let no_usable_default = default
                    .as_ref()
                    .map(|default| default.last_check_ok == Some(false))
                    .unwrap_or(true);
                if no_usable_default {
                    RuntimesRepo::set_default(conn, &language.id, Some(id))?;
                }
                created.push(RuntimesRepo::get(conn, id)?.ok_or_else(|| {
                    AppError::InternalError {
                        message: "runtime vanished right after insert".into(),
                    }
                })?);
            }
            Ok(created)
        })?;
        // 事务里 record_check 落的健康记录随这次提交生效，提交后再广播一次
        if !created.is_empty() {
            emit_runtimes_changed(app);
        }
        Ok(created)
    }
}

/// 运行时健康记录变化后通知前端刷新列表；测试里没有 AppHandle，安静跳过。
fn emit_runtimes_changed(app: Option<&AppHandle>) {
    if let Some(app) = app {
        events::emit(app, AppEvent::RuntimesChanged, ());
    }
}

/// 内置语言除默认程序外常见的可执行文件名：PowerShell 7 的 pwsh、Python 启动器 py、带版本号的 lua。
/// 只给「检测已安装的程序」用，运行路径不读这里。
fn aliases(language_id: &str) -> &'static [&'static str] {
    match language_id {
        "python" => &["python3", "py"],
        "powershell" => &["pwsh"],
        "lua" => &["lua54", "lua5.4", "lua53", "lua5.3", "luajit"],
        _ => &[],
    }
}

/// 候选的程序名，按优先级：语言定义的默认程序在前，然后是常见的别名。
fn program_names(def: &LanguageDef) -> Vec<String> {
    let mut names = vec![def.default_program.trim().to_string()];
    names.extend(aliases(&def.id).iter().map(|name| name.to_string()));
    names.into_iter().filter(|name| !name.is_empty()).collect()
}

/// Windows 上到 PATH 上找要带扩展名：没带的原名之外逐个试 .exe / .cmd / .bat。
/// 带点不算带扩展名（lua5.4 的 `.4` 不是），已带可执行扩展名的才原样返回。
fn variants(name: &str) -> Vec<String> {
    if !cfg!(windows)
        || [".exe", ".cmd", ".bat"]
            .iter()
            .any(|ext| name.to_lowercase().ends_with(ext))
    {
        return vec![name.to_string()];
    }
    std::iter::once(name.to_string())
        .chain(
            [".exe", ".cmd", ".bat"]
                .iter()
                .map(|ext| format!("{name}{ext}")),
        )
        .collect()
}

/// 已登记的运行时就是检测到的这个程序。路径相同，或者运行时存的是裸名字而候选正是它在 PATH 上
/// 解析到的那个。只按文件名对不够：Python 启动器列出的其他安装也叫 python.exe，各有各的版本，
/// 不能被裸名字的运行时认领，否则既标成「已登记」、登记时又被当成重复跳过。
fn is_same_program(runtime: &RuntimeDto, candidate: &str) -> bool {
    if !same_program(&runtime.program, candidate) {
        return false;
    }
    let bare = Path::new(&runtime.program)
        .parent()
        .is_some_and(|dir| dir.as_os_str().is_empty());
    if !bare || !Path::new(candidate).is_absolute() {
        return true;
    }
    variants(&runtime.program)
        .iter()
        .find_map(|file| first_on_path(file))
        .is_some_and(|hit| program_key(&hit.to_string_lossy()) == program_key(candidate))
}

/// 这台机器上某种语言能找到的可执行文件：`extra`（Python 启动器列出的真实安装）与
/// 绝对路径的看在不在，其余到 PATH 上找；bash 与 R 另有 PATH 之外的来源，
/// 各自都能不能用到探测时才见分晓。
fn resolve_candidates(def: &LanguageDef, extra: &[String]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut push = |program: String| {
        let key = program_key(&program);
        if !program.is_empty() && !found.iter().any(|p| program_key(p) == key) {
            found.push(program);
        }
    };
    let def_names = program_names(def);
    let names = extra
        .iter()
        .map(String::as_str)
        .chain(def_names.iter().map(String::as_str));
    for name in names {
        let path = Path::new(name);
        let hit = if path.is_absolute() {
            path.is_file().then(|| path.to_path_buf())
        } else {
            variants(name).iter().find_map(|file| first_on_path(file))
        };
        if let Some(hit) = hit {
            push(hit.to_string_lossy().into_owned());
        }
    }
    // PATH 上的 bash 可能是 WSL 的启动器，Git 自带的也算一个候选
    let extra = match def.id.as_str() {
        "bash" => git_bash(),
        "r" => rscript_installation(),
        _ => None,
    };
    if let Some(hit) = extra {
        push(hit.to_string_lossy().into_owned());
    }
    found
}

/// `py -0p` 列出的各 Python 安装的真实解释器路径：不在 PATH 的安装只有启动器知道，
/// 而 PATH 上的 py.exe 会按脚本的 shebang 回 PATH 上找解释器、落到坏垫片。
/// 仅 Windows；没装启动器、超时、非 0 退出都当作没有。
async fn py_launcher_installs() -> Vec<String> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let mut cmd = tokio::process::Command::new("py");
    cmd.arg("-0p");
    let out = match capture_once(cmd, None, Duration::from_secs(5)).await {
        Ok(out) if out.status.success() => out,
        _ => return Vec::new(),
    };
    parse_py_installs(&decode_output(&out.stdout))
}

/// 解析 `py -0p` 的输出行（形如 ` -V:3.11 *        D:\...\Python311\python.exe`）。
fn parse_py_installs(output: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if !line.starts_with('-') {
            continue;
        }
        // 路径可能带空格：默认标记 `*` 之后的整段才是路径，没有标记就跳过开头的版本标签
        let path = match line.split_once('*') {
            Some((_, rest)) => rest.trim(),
            None => line
                .split_once(char::is_whitespace)
                .map(|(_, rest)| rest.trim())
                .unwrap_or_default(),
        };
        if !path.is_empty() && !found.iter().any(|p| p == path) {
            found.push(path.to_string());
        }
    }
    found
}

/// R 的安装器默认不把它加进 PATH：到常见安装目录的 `R\R-*` 下找 Rscript，多个版本取最高的。
fn rscript_installation() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let mut found: Vec<(Vec<u64>, PathBuf)> = Vec::new();
    for root in ["ProgramW6432", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
    {
        let Ok(entries) = std::fs::read_dir(Path::new(&root).join("R")) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("R-") {
                continue;
            }
            for bin in ["bin", "bin/x64"] {
                let candidate = entry.path().join(bin).join("Rscript.exe");
                if candidate.is_file() {
                    found.push((version_key(&name), candidate));
                }
            }
        }
    }
    found.sort_by_key(|(version, _)| version.clone());
    found.pop().map(|(_, path)| path)
}

/// `R-4.11.0` → `[4, 11, 0]`：按数值比较版本，字符串比较会把 4.11 排在 4.9 前面。
fn version_key(folder: &str) -> Vec<u64> {
    folder
        .trim_start_matches("R-")
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// 末尾一段非空文字（最多 PROBE_TEXT_CHARS 个字符）：探测输出取最后一行，错误取 stderr 尾部。
fn tail(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .rev()
        .find(|line| !line.is_empty())
        .unwrap_or("");
    line.chars().take(PROBE_TEXT_CHARS).collect()
}

/// 校验并归一化：名称与程序去首尾空白，前缀参数从一行文字拆成数组。
fn validate(payload: &RuntimeSave) -> Result<(String, String, Vec<String>), AppError> {
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::coded(
            "scripts.runtime_name_invalid",
            payload.name.trim(),
        ));
    }
    let program = payload.program.trim();
    if program.is_empty() {
        return Err(AppError::coded("scripts.runtime_program_required", ""));
    }
    let args = split_args(&payload.args)?;
    if args.len() > MAX_ARGS {
        return Err(AppError::coded(
            "scripts.runtime_args_invalid",
            payload.args.trim(),
        ));
    }
    Ok((name.to_string(), program.to_string(), args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ScriptCreate;
    use crate::repository::scripts::ScriptsRepo;
    use crate::test_support::TempDir;

    fn save(name: &str, language_id: &str, program: &str) -> RuntimeSave {
        RuntimeSave {
            name: name.into(),
            language_id: language_id.into(),
            program: program.into(),
            args: String::new(),
            is_default: false,
        }
    }

    /// 校验错误必须带码，返回该码
    fn code_of<T: std::fmt::Debug>(result: Result<T, AppError>) -> &'static str {
        match result.expect_err("must be rejected") {
            AppError::Coded { code, .. } => code,
            other => panic!("expected coded error, got {other:?}"),
        }
    }

    #[test]
    fn program_env_detects_directory_and_venv() {
        let dir = TempDir::new("program-env");
        std::fs::create_dir_all(dir.path().join("venv").join("Scripts")).expect("venv layout");
        std::fs::write(dir.path().join("venv").join("pyvenv.cfg"), "home = x").expect("pyvenv.cfg");
        let python = dir.path().join("venv").join("Scripts").join("python.exe");

        let info = inspect_program(&python.to_string_lossy());
        assert_eq!(
            info.dir.as_deref(),
            Some(dir.path().join("venv").join("Scripts").as_path())
        );
        assert_eq!(
            info.venv_root.as_deref(),
            Some(dir.path().join("venv").as_path())
        );

        // 裸名字没有目录可前插
        let bare = inspect_program("python");
        assert_eq!(
            bare,
            ProgramEnv {
                dir: None,
                venv_root: None
            }
        );
        // 不在 venv 里的程序只有目录
        let plain = inspect_program(&dir.path().join("node.exe").to_string_lossy());
        assert_eq!(plain.venv_root, None);
        assert_eq!(plain.dir.as_deref(), Some(dir.path()));

        let mut env = HashMap::new();
        apply_program_env(&mut env, &info);
        assert_eq!(
            env["VIRTUAL_ENV"],
            dir.path().join("venv").to_string_lossy()
        );
        assert!(env["PATH"].starts_with(
            dir.path()
                .join("venv")
                .join("Scripts")
                .to_string_lossy()
                .as_ref()
        ));
        // 运行路径不注入 PYTHONUTF8
        assert!(!env.contains_key("PYTHONUTF8"));
    }

    #[test]
    fn save_validation() {
        assert_eq!(
            code_of(validate(&save("  ", "python", "python"))),
            "scripts.runtime_name_invalid"
        );
        assert_eq!(
            code_of(validate(&save(&"x".repeat(65), "python", "python"))),
            "scripts.runtime_name_invalid"
        );
        assert_eq!(
            code_of(validate(&save("ok", "python", "  "))),
            "scripts.runtime_program_required"
        );
        let mut too_many = save("ok", "python", "python");
        too_many.args = (1..=33)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(code_of(validate(&too_many)), "scripts.runtime_args_invalid");

        // 归一化：名称、程序去空白，前缀参数拆成数组
        let normalized = validate(&RuntimeSave {
            args: " -NoProfile  -File ".into(),
            ..save("  py  ", "python", " python.exe ")
        })
        .expect("valid");
        assert_eq!(
            normalized,
            (
                "py".to_string(),
                "python.exe".to_string(),
                vec!["-NoProfile".to_string(), "-File".to_string()]
            )
        );
    }

    #[test]
    fn defaults_names_and_deletion_rules() {
        let dir = TempDir::new("rt-service");
        let db = Database::in_memory(dir.path()).expect("in-memory db");

        // 迁移给每种语言建了一个默认运行时
        let python_default = RuntimeService::resolve(&db, "python", None)
            .expect("resolve")
            .expect("python has a default");
        assert!(python_default.is_default);

        // 新增时勾选默认：原来的默认让位，每种语言只有一个默认
        let venv = RuntimeService::create(
            &db,
            RuntimeSave {
                is_default: true,
                ..save("venv", "python", "C:/venv/python.exe")
            },
        )
        .expect("create");
        assert!(venv.is_default);
        assert_eq!(
            RuntimeService::resolve(&db, "python", None)
                .expect("resolve")
                .map(|r| r.id),
            Some(venv.id)
        );

        // 名称不分大小写唯一
        assert_eq!(
            code_of(RuntimeService::create(
                &db,
                save("VENV", "python", "python")
            )),
            "scripts.runtime_name_exists"
        );
        // 不认识的语言
        assert_eq!(
            code_of(RuntimeService::create(&db, save("r", "nope", "x"))),
            "scripts.language_not_found"
        );

        // 语言不可改
        assert_eq!(
            code_of(RuntimeService::update(
                &db,
                venv.id,
                save("venv", "node-js", "x")
            )),
            "scripts.runtime_language_mismatch"
        );
        // 取消默认：语言可以没有默认
        RuntimeService::update(&db, venv.id, save("venv", "python", "C:/venv/python.exe"))
            .expect("update");
        assert!(RuntimeService::resolve(&db, "python", None)
            .expect("resolve")
            .is_none());
        assert_eq!(
            code_of(RuntimeService::resolve(&db, "python", Some(9999))),
            "scripts.runtime_not_found"
        );

        // 被脚本绑定后不能删，错误里点名
        let bound = RuntimeService::set_default(&db, venv.id).expect("set default");
        let script_id = db
            .with_conn(|conn| {
                ScriptsRepo::create(
                    conn,
                    &ScriptCreate {
                        name: "s".into(),
                        description: String::new(),
                        body: String::new(),
                        language_id: "python".into(),
                        params_schema: Vec::new(),
                    },
                )
            })
            .expect("create script")
            .id;
        db.with_conn(|conn| {
            conn.execute("UPDATE scripts SET runtime_id = ?1", [bound.id])
                .expect("bind script");
            Ok(())
        })
        .expect("bind");
        let err = RuntimeService::delete(&db, venv.id).expect_err("bound");
        assert!(
            matches!(&err, AppError::Coded { code: "scripts.runtime_bound", message } if message == "s"),
            "got: {err:?}"
        );
        db.with_conn(|conn| {
            conn.execute(
                "UPDATE scripts SET runtime_id = NULL WHERE id = ?1",
                [script_id],
            )
            .expect("unbind");
            Ok(())
        })
        .expect("unbind");
        RuntimeService::delete(&db, venv.id).expect("unbound runtime can be deleted");
        assert_eq!(
            code_of(RuntimeService::delete(&db, venv.id)),
            "scripts.runtime_not_found"
        );
    }

    #[test]
    fn tail_keeps_last_nonempty_line_within_limit() {
        assert_eq!(tail("first\n\n 3.11.15 \r\n"), "3.11.15");
        assert_eq!(tail(""), "");
        assert_eq!(tail(&"x".repeat(500)).chars().count(), PROBE_TEXT_CHARS);
    }

    #[test]
    fn health_is_recorded_and_cleared_when_program_changes() {
        let dir = TempDir::new("rt-health");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        let runtime = RuntimeService::resolve(&db, "python", None)
            .expect("resolve")
            .expect("python default");
        let health = |id: i64| {
            let rt = RuntimeService::get(&db, id).expect("get");
            (rt.last_check_at, rt.last_check_ok, rt.last_check_detail)
        };
        assert_eq!(health(runtime.id), (None, None, None));

        let unusable = AppError::coded("scripts.runtime_spawn_failed", "python: not found");
        RuntimeService::note_run(None, &db, runtime.id, Err(&unusable));
        assert_eq!(health(runtime.id).1, Some(false));
        assert_eq!(health(runtime.id).2.as_deref(), Some("python: not found"));

        // 脚本正常结束：只更新时间与结论，保留上次的说明
        RuntimeService::note_run(None, &db, runtime.id, Ok(()));
        let (at, ok, detail) = health(runtime.id);
        assert!(at.is_some() && ok == Some(true));
        assert_eq!(detail.as_deref(), Some("python: not found"));

        // 只改名字：记录留着；改了程序：记录清空
        RuntimeService::update(&db, runtime.id, save("renamed", "python", "python"))
            .expect("rename");
        assert!(health(runtime.id).0.is_some());
        RuntimeService::update(
            &db,
            runtime.id,
            save("renamed", "python", "D:/other/python.exe"),
        )
        .expect("repoint");
        assert_eq!(health(runtime.id), (None, None, None));

        // 不是运行时本身的错（语言不存在）不留记录
        let missing = AppError::coded("scripts.language_not_found", "nope");
        RuntimeService::note_run(None, &db, runtime.id, Err(&missing));
        assert_eq!(health(runtime.id).1, None);
    }

    #[test]
    fn register_detected_names_after_version_and_fixes_broken_default() {
        let dir = TempDir::new("rt-detect");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        let seeded = RuntimeService::resolve(&db, "lua", None)
            .expect("resolve")
            .expect("lua default");
        // 迁移给的默认已经跑失败：新登记的顶上
        let failed = AppError::coded("scripts.runtime_spawn_failed", "lua: not found");
        RuntimeService::note_run(None, &db, seeded.id, Err(&failed));

        let created = RuntimeService::register_detected(
            None,
            &db,
            &[
                DetectedSave {
                    language_id: "lua".into(),
                    program: "D:/lua/lua54.exe".into(),
                    version: "Lua 5.4".into(),
                },
                // 已经登记过的程序（不分大小写、不分斜杠）不重复建
                DetectedSave {
                    language_id: "lua".into(),
                    program: "d:\\LUA\\lua54.exe".into(),
                    version: "Lua 5.4".into(),
                },
                // 裸名字的运行时只认它在 PATH 上解析到的那个：别处安装的 python.exe 不算登记过，
                // 不然迁移建的裸名字默认会把它认领，真的解释器永远登记不上
                DetectedSave {
                    language_id: "python".into(),
                    program: "D:/onlytool-test/python.exe".into(),
                    version: "3.12.1".into(),
                },
            ],
        )
        .expect("register");
        assert_eq!(created.len(), 2);
        assert_eq!(created[0].name, "Lua 5.4");
        assert!(created[0].is_default);
        // 检测时探测通过的结果落在新运行时上
        assert_eq!(created[0].last_check_ok, Some(true));
        assert_eq!(created[0].last_check_detail.as_deref(), Some("Lua 5.4"));
        assert_eq!(created[1].name, "Python 3.12.1");
        // 默认是好的就不抢
        assert!(!created[1].is_default);
        assert_eq!(created[1].last_check_detail.as_deref(), Some("3.12.1"));
        assert_eq!(
            RuntimeService::resolve(&db, "lua", None)
                .expect("resolve")
                .map(|rt| rt.id),
            Some(created[0].id)
        );

        // 同名再加一个（另一处安装、文件名相同但路径不同）：名称加序号；默认是好的就不抢
        let second = RuntimeService::register_detected(
            None,
            &db,
            &[DetectedSave {
                language_id: "lua".into(),
                program: "D:/other/lua54.exe".into(),
                version: "Lua 5.4".into(),
            }],
        )
        .expect("register again");
        assert_eq!(second[0].name, "Lua 5.4 (1)");
        assert!(!second[0].is_default);

        assert_eq!(
            code_of(RuntimeService::register_detected(
                None,
                &db,
                &[DetectedSave {
                    language_id: "nope".into(),
                    program: "x".into(),
                    version: String::new(),
                }]
            )),
            "scripts.language_not_found"
        );
    }

    fn language(id: &str, default_program: &str) -> LanguageDef {
        crate::domain::built_in_languages()
            .into_iter()
            .find(|def| def.id == id)
            .map(|def| LanguageDef {
                default_program: default_program.into(),
                ..def
            })
            .expect("built-in language")
    }

    #[test]
    fn candidates_follow_default_program_then_aliases() {
        let python = program_names(&language("python", " python "));
        assert_eq!(python, ["python", "python3", "py"]);
        // 没有别名的语言只有默认程序；空的不列
        assert_eq!(
            program_names(&language("javascript", "")),
            Vec::<String>::new()
        );
        assert_eq!(program_names(&language("javascript", "node")), ["node"]);
        // Windows 上找的时候给裸名字补扩展名
        assert_eq!(
            variants("node"),
            ["node", "node.exe", "node.cmd", "node.bat"]
        );
        assert_eq!(variants("pwsh.exe"), ["pwsh.exe"]);
        // 带点不算带扩展名：lua5.4 在 PATH 上是 lua5.4.exe
        assert_eq!(
            variants("lua5.4"),
            ["lua5.4", "lua5.4.exe", "lua5.4.cmd", "lua5.4.bat"]
        );
        // 可执行扩展名不分大小写
        assert_eq!(variants("py.BAT"), ["py.BAT"]);
    }

    #[test]
    fn py_installs_parse_paths_even_with_spaces_and_default_mark() {
        let output = "Installed Pythons found by py Launcher for Windows\r\n\
             -V:3.11 *        D:\\workspace\\environment\\Python 311\\python.exe\r\n\
             -V:3.12          C:\\Users\\a b\\AppData\\Local\\Programs\\Python\\Python312\\python.exe\r\n\
             -3.10-64         C:\\Python310\\python.exe\r\n\
             \r\n";
        assert_eq!(
            parse_py_installs(output),
            [
                r"D:\workspace\environment\Python 311\python.exe".to_string(),
                r"C:\Users\a b\AppData\Local\Programs\Python\Python312\python.exe".to_string(),
                r"C:\Python310\python.exe".to_string(),
            ]
        );
        assert!(parse_py_installs("").is_empty());
    }

    #[test]
    fn r_versions_compare_numerically() {
        let mut folders = ["R-4.9.0", "R-4.11.0", "R-3.6.3"];
        folders.sort_by_key(|name| version_key(name));
        assert_eq!(folders, ["R-3.6.3", "R-4.9.0", "R-4.11.0"]);
    }
}
