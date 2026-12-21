//! 脚本执行内核：机制（流式截断/取消令牌/杀树/运行注册表），不含单飞等策略。

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::domain::{OutputTruncation, ScriptOutputStream, ScriptRunStatus};
use crate::errors::AppError;
use crate::infrastructure::process::{decode_output, kill_tree, no_window};
use crate::infrastructure::utf8::Utf8Accumulator;

/// 单流 head 区上限（前 768KiB 原样保留）。
pub const OUTPUT_HEAD_CAP_BYTES: usize = 768 * 1024;
/// 单流 tail 区上限（末 256KiB；traceback 多在末尾，纯头截断会丢最有价值部分）。
pub const OUTPUT_TAIL_CAP_BYTES: usize = 256 * 1024;
/// reader 读取块大小。
const READ_CHUNK: usize = 8 * 1024;
/// kill 后 wait 的防御性兜底（TerminateProcess/SIGKILL 后应立即返回）。
const KILL_GRACE: Duration = Duration::from_secs(10);
/// reader 汇合兜底（极端情况：孙进程继承管道句柄不退出）：到点中止 reader，已读内容保留。
const READER_GRACE: Duration = Duration::from_secs(5);

/// 输出回调：每读到一段增量解码后的文本调用一次（流式预览用），在 reader 任务里执行。
pub type OutputSink = Arc<dyn Fn(ScriptOutputStream, &str) + Send + Sync>;

/// spawn 选项。
pub struct SpawnOptions {
    pub program: String,
    pub args: Vec<String>,
    /// 原样接在命令行末尾、不经 argv 转义的一段（cmd `/c` 用）；仅 Windows 有效
    pub raw_arg: Option<String>,
    pub cwd: PathBuf,
    pub env: HashMap<String, String>,
    /// 写入子进程 stdin 的 JSON 文档（`passAs=stdin` 参数的类型化投影）。
    pub stdin_json: Value,
    /// 运行超时（机制参数化；取全局默认还是单脚本覆盖属 service 层策略）。
    pub timeout: Duration,
    /// 流式输出回调；None 时只收集不推送。
    pub on_output: Option<OutputSink>,
}

/// 运行结果（IPC 无关的内核形态；由 service 组装为 ScriptRunResult）。
#[derive(Debug)]
pub struct RunOutcome {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    /// 输出超过上限、中段被丢弃时各有记录
    pub stdout_truncation: Option<OutputTruncation>,
    pub stderr_truncation: Option<OutputTruncation>,
    pub status: ScriptRunStatus,
    /// 进程是否真的启动过：取消先于启动时为 false（这类运行不记进历史）。
    pub spawned: bool,
}

/// 单次运行在登记表里的占用：归属脚本 + 取消令牌。
struct RegisteredRun {
    script_id: i64,
    token: CancellationToken,
}

/// 登记被拒的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterDenied {
    /// 同一脚本已有运行在进行
    SameScriptRunning,
    /// 活动运行数已达上限
    LimitReached,
}

/// 运行登记表：run_id → 占用。同一脚本至多一个运行，活动运行总数不超过调用方给的上限。
/// 检查与登记在同一锁临界区内原子完成；不跨 await 持锁。
#[derive(Default)]
pub struct ScriptRunRegistry {
    runs: Mutex<HashMap<Uuid, RegisteredRun>>,
}

impl ScriptRunRegistry {
    pub fn global() -> &'static ScriptRunRegistry {
        static REGISTRY: OnceLock<ScriptRunRegistry> = OnceLock::new();
        REGISTRY.get_or_init(ScriptRunRegistry::default)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, RegisteredRun>> {
        // 锁中毒恢复：一次运行中的 panic 不应永久破坏取消能力
        self.runs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 原子登记：同一脚本没有活动运行、且总数未达 `limit` 时登记并返回该 run 的取消令牌。
    pub fn try_register(
        &self,
        run_id: Uuid,
        script_id: i64,
        limit: usize,
    ) -> Result<CancellationToken, RegisterDenied> {
        let mut runs = self.lock();
        if runs.values().any(|run| run.script_id == script_id) {
            return Err(RegisterDenied::SameScriptRunning);
        }
        if runs.len() >= limit {
            return Err(RegisterDenied::LimitReached);
        }
        let token = CancellationToken::new();
        runs.insert(
            run_id,
            RegisteredRun {
                script_id,
                token: token.clone(),
            },
        );
        Ok(token)
    }

    pub fn unregister(&self, run_id: &Uuid) {
        self.lock().remove(run_id);
    }

    /// 取消某脚本的活动运行；没有在跑的返回 false。
    pub fn cancel_script(&self, script_id: i64) -> bool {
        let mut cancelled = false;
        for run in self.lock().values() {
            if run.script_id == script_id {
                run.token.cancel();
                cancelled = true;
            }
        }
        cancelled
    }

    /// 取消全部活动运行。
    pub fn cancel_all(&self) {
        for run in self.lock().values() {
            run.token.cancel();
        }
    }
}

/// 流式执行子进程并收集带上限的输出。
///
/// - stdout/stderr 各由独立 reader 任务并发读取（串行会因 pipe 写满死锁）；
/// - 超限后继续读但丢弃，直到 EOF（停止读会让子进程永久阻塞在 write 上）；
/// - reader 不感知取消：取消经 token → 杀进程 → 写端关闭 → reader 读到 EOF 自然结束；
/// - stdin JSON 由独立任务写入（大参数正是 stdin 通道用途，不能阻塞主流程）；
/// - 传了 `on_output` 时每读到一段就增量解码后推给回调（只做预览，最终结果仍以
///   汇出的完整输出为准）。
pub async fn spawn_and_stream(
    opts: SpawnOptions,
    token: CancellationToken,
) -> Result<RunOutcome, AppError> {
    // pre-spawn 取消：直接返回空结果，不进杀进程路径
    if token.is_cancelled() {
        return Ok(RunOutcome {
            exit_code: None,
            stdout: String::new(),
            stderr: String::new(),
            stdout_truncation: None,
            stderr_truncation: None,
            status: ScriptRunStatus::Cancelled,
            spawned: false,
        });
    }

    let mut cmd = Command::new(&opts.program);
    cmd.args(&opts.args)
        .current_dir(&opts.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .env_clear();
    for (k, v) in &opts.env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    if let Some(raw) = &opts.raw_arg {
        cmd.raw_arg(raw);
    }
    // GUI 父进程必加：抑制 console 分配（0xC0000142 根因 + 闪窗），见 infrastructure::process
    no_window(&mut cmd);

    let mut child = cmd.spawn().map_err(|e| {
        AppError::coded(
            "scripts.runtime_spawn_failed",
            format!("{}: {e}", opts.program),
        )
    })?;

    spawn_stdin_writer(&mut child, &opts.stdin_json);

    let stdout_stream = child.stdout.take().map(|p| {
        let out = new_output();
        let task = tokio::spawn(read_capped(
            p,
            ScriptOutputStream::Stdout,
            opts.on_output.clone(),
            Arc::clone(&out),
        ));
        (task, out)
    });
    let stderr_stream = child.stderr.take().map(|p| {
        let out = new_output();
        let task = tokio::spawn(read_capped(
            p,
            ScriptOutputStream::Stderr,
            opts.on_output.clone(),
            Arc::clone(&out),
        ));
        (task, out)
    });

    let pid = child.id();
    let wait_fut = child.wait();
    tokio::pin!(wait_fut);

    let (status, status_kind) = tokio::select! {
        res = &mut wait_fut => {
            let status = res.map_err(|e| AppError::InternalError {
                message: format!("wait script process: {e}"),
            })?;
            // 自然完成与取消同时到达时以取消语义呈现
            let run_status = if token.is_cancelled() {
                ScriptRunStatus::Cancelled
            } else {
                ScriptRunStatus::from_exit(status.code())
            };
            (status, run_status)
        }
        _ = token.cancelled() => {
            kill_tree_offload(pid).await;
            (wait_after_kill(&mut wait_fut).await?, ScriptRunStatus::Cancelled)
        }
        _ = tokio::time::sleep(opts.timeout) => {
            kill_tree_offload(pid).await;
            (wait_after_kill(&mut wait_fut).await?, ScriptRunStatus::TimedOut)
        }
    };

    let (stdout, stdout_truncation) = match stdout_stream {
        Some((task, out)) => join_limited(task, out).await,
        None => (String::new(), None),
    };
    let (stderr, stderr_truncation) = match stderr_stream {
        Some((task, out)) => join_limited(task, out).await,
        None => (String::new(), None),
    };

    Ok(RunOutcome {
        exit_code: status.code(),
        stdout,
        stderr,
        stdout_truncation,
        stderr_truncation,
        status: status_kind,
        spawned: true,
    })
}

/// stdin 写入任务：写完 JSON 后 drop 关闭管道（脚本侧 `json.load(sys.stdin)` 返回）。
/// 独立任务避免大 JSON 阻塞主流程；脚本被杀后写端失败，任务自然结束。
fn spawn_stdin_writer(child: &mut Child, stdin_json: &Value) {
    if let Some(mut stdin) = child.stdin.take() {
        let payload = serde_json::to_vec(stdin_json).unwrap_or_else(|_| b"{}".to_vec());
        tokio::spawn(async move {
            let _ = stdin.write_all(&payload).await;
        });
    }
}

/// 单条流的输出累积，reader 与汇合处共享：reader 被中止时已读的内容仍取得出来。
type SharedOutput = Arc<Mutex<LimitedOutput>>;

fn new_output() -> SharedOutput {
    Arc::new(Mutex::new(LimitedOutput::new(
        OUTPUT_HEAD_CAP_BYTES,
        OUTPUT_TAIL_CAP_BYTES,
    )))
}

/// 读到 EOF 或管道出错为止；每段先计入共享的累积，再按需推给流式回调。
async fn read_capped<R: AsyncRead + Unpin>(
    mut reader: R,
    stream: ScriptOutputStream,
    on_output: Option<OutputSink>,
    out: SharedOutput,
) {
    let mut acc = Utf8Accumulator::new();
    let mut buf = vec![0u8; READ_CHUNK];
    loop {
        match reader.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => {
                out.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(&buf[..n]);
                // 流式预览用增量解码：跨 chunk 劈开的多字节字符扣留到下一轮
                if let Some(sink) = &on_output {
                    let text = acc.push(&buf[..n]);
                    if !text.is_empty() {
                        sink(stream, &text);
                    }
                }
            }
            Err(e) => {
                // 取消/杀进程导致的管道错误：保留已读内容
                tracing::debug!("script output read stopped: {e}");
                break;
            }
        }
    }
}

async fn wait_after_kill<F>(fut: F) -> Result<std::process::ExitStatus, AppError>
where
    F: Future<Output = std::io::Result<std::process::ExitStatus>>,
{
    match tokio::time::timeout(KILL_GRACE, fut).await {
        Ok(Ok(status)) => Ok(status),
        Ok(Err(e)) => Err(AppError::InternalError {
            message: format!("wait script after kill: {e}"),
        }),
        Err(_) => Err(AppError::InternalError {
            message: "script process did not exit after kill".into(),
        }),
    }
}

/// 汇合 reader 并取回累积的输出；超时中止或任务异常时已读内容照常保留，只缺还没读到的部分。
async fn join_limited(
    task: JoinHandle<()>,
    out: SharedOutput,
) -> (String, Option<OutputTruncation>) {
    let abort = task.abort_handle();
    let mut task = task;
    let joined = tokio::time::timeout(READER_GRACE, &mut task).await;
    match joined {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            tracing::warn!("script output reader failed: {e}");
        }
        Err(_) => {
            // 防御：孙进程持有管道不退出。等 reader 真正停下再取，结果返回后不再有输出事件
            tracing::warn!("script output reader grace timeout, aborting");
            abort.abort();
            let _ = task.await;
        }
    }
    std::mem::replace(
        &mut *out.lock().unwrap_or_else(|e| e.into_inner()),
        LimitedOutput::new(0, 0),
    )
    .finish()
}

/// 杀树是同步阻塞调用（taskkill 数十到数百毫秒）：经阻塞线程池执行，不占 tokio worker。
async fn kill_tree_offload(pid: Option<u32>) {
    let _ = tokio::task::spawn_blocking(move || kill_tree(pid)).await;
}

/// 带上限的输出累积器：head 区（前 head_cap 字节）+ tail 区（末 tail_cap 字节，
/// VecDeque 按总字节数淘汰最旧）。总量恒 ≤ head_cap + tail_cap。
pub struct LimitedOutput {
    head_cap: usize,
    tail_cap: usize,
    head: Vec<u8>,
    tail: VecDeque<Vec<u8>>,
    tail_len: usize,
    total: usize,
    dropped_middle: bool,
}

impl LimitedOutput {
    pub fn new(head_cap: usize, tail_cap: usize) -> Self {
        LimitedOutput {
            head_cap,
            tail_cap,
            head: Vec::new(),
            tail: VecDeque::new(),
            tail_len: 0,
            total: 0,
            dropped_middle: false,
        }
    }

    /// 累积一段输出；超限后继续计入 total 但中段被丢弃。
    pub fn push(&mut self, bytes: &[u8]) {
        self.total += bytes.len();
        if self.head.len() < self.head_cap {
            let take = bytes.len().min(self.head_cap - self.head.len());
            self.head.extend_from_slice(&bytes[..take]);
            self.push_tail(&bytes[take..]);
        } else {
            self.dropped_middle = true;
            self.push_tail(bytes);
        }
    }

    fn push_tail(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.dropped_middle = true;
        // 单段超过 tail_cap 时只保留末尾
        let bytes = if bytes.len() > self.tail_cap {
            &bytes[bytes.len() - self.tail_cap..]
        } else {
            bytes
        };
        self.tail.push_back(bytes.to_vec());
        self.tail_len += bytes.len();
        while self.tail_len > self.tail_cap {
            let front_len = self.tail.front().map(Vec::len).unwrap_or(0);
            if front_len <= self.tail_len - self.tail_cap {
                let front = self.tail.pop_front();
                self.tail_len -= front_len;
                debug_assert!(front.is_some());
            } else {
                // 需要劈开最旧段
                let excess = self.tail_len - self.tail_cap;
                if let Some(front) = self.tail.front_mut() {
                    front.drain(..excess);
                }
                self.tail_len -= excess;
                break;
            }
        }
    }

    /// 汇出最终文本：head + tail 拼接后经 `decode_output` 解码；
    /// tail 前导残缺字节（UTF-8 多字节字符劈开）先丢弃，接缝处至多一个 U+FFFD
    /// （对 GB18030 字节流，该 skip 可能多丢 ≤3 字节——接缝字符本就在丢弃语义内）。
    /// 文本只有进程的输出；中段被丢弃时另返回截断幅度，提示由调用方按界面语言给。
    pub fn finish(self) -> (String, Option<OutputTruncation>) {
        let mut buf = Vec::with_capacity(self.head.len() + self.tail_len);
        buf.extend_from_slice(&self.head);
        let mut tail: Vec<u8> = Vec::with_capacity(self.tail_len);
        for chunk in &self.tail {
            tail.extend_from_slice(chunk);
        }
        let skip = tail
            .iter()
            .take(3)
            .take_while(|b| *b & 0xC0 == 0x80)
            .count();
        buf.extend_from_slice(&tail[skip..]);

        let kept = buf.len();
        let truncation = (self.total > kept).then_some(OutputTruncation {
            total_bytes: self.total as i64,
            kept_bytes: kept as i64,
        });
        (decode_output(&buf), truncation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_output_short_passthrough() {
        let mut o = LimitedOutput::new(100, 50);
        o.push(b"hello");
        assert_eq!(o.finish(), ("hello".to_string(), None));
    }

    #[test]
    fn limited_output_keeps_head_and_tail_drops_middle() {
        let mut o = LimitedOutput::new(10, 10);
        // head: "0123456789"（10B），随后 10B 中段被丢弃，tail 保留最后 10B
        o.push(b"0123456789");
        o.push(b"AAAAAAAAAA");
        o.push(b"BBBBBBBBBB");
        let (text, truncation) = o.finish();
        assert_eq!(text, "0123456789BBBBBBBBBB");
        // 文本里不留标记：截断幅度单独给出，提示由调用方按界面语言写
        assert_eq!(
            truncation,
            Some(OutputTruncation {
                total_bytes: 30,
                kept_bytes: 20,
            })
        );
    }

    #[test]
    fn limited_output_single_oversize_push_keeps_end() {
        let mut o = LimitedOutput::new(4, 4);
        o.push(b"0123456789"); // head 4B + tail 末 4B
        let (text, truncation) = o.finish();
        assert_eq!(text, "01236789");
        assert_eq!(
            truncation,
            Some(OutputTruncation {
                total_bytes: 10,
                kept_bytes: 8,
            })
        );
    }

    #[test]
    fn limited_output_utf8_seam_bounded_artifact() {
        // "界" 是 3 字节 (E7 95 8C)；head 5B 劈开它，tail 以完整字符开始
        let mut o = LimitedOutput::new(5, 16);
        o.push("abc\u{754c}defgh".as_bytes()); // abc + 界(3B) + defgh
        let (text, _) = o.finish();
        // 接缝伪影限于单字符：UTF-8 流的 dangling E7 95 在 GB18030 回退下
        // 解成一个 GBK 字符（或 U+FFFD）——均不产生双重 FFFD
        assert!(text.starts_with("abc"), "text was: {text}");
        assert!(text.contains("defgh"), "text was: {text}");
        assert!(!text.contains("\u{FFFD}\u{FFFD}"));
    }

    #[test]
    fn limited_output_decodes_gbk_fallback() {
        // 中文 Windows Python <3.15 管道默认编码 cp936/GBK
        let (gbk, _, _) = encoding_rs::GB18030.encode("用户：222\n创建文件：output.txt\n");
        let mut o = LimitedOutput::new(4096, 1024);
        o.push(&gbk);
        let (text, _) = o.finish();
        assert!(text.contains("用户：222"), "text was: {text}");
        assert!(text.contains("创建文件：output.txt"), "text was: {text}");
    }

    #[test]
    fn limited_output_valid_utf8_passthrough() {
        let mut o = LimitedOutput::new(4096, 1024);
        o.push("用户：222".as_bytes());
        assert_eq!(o.finish(), ("用户：222".to_string(), None));
    }

    #[test]
    fn limited_output_gbk_truncated_still_decodes() {
        let volume = "用户名测试行\n".repeat(64);
        let (gbk, _, _) = encoding_rs::GB18030.encode(&volume);
        let mut o = LimitedOutput::new(32, 32); // 极小上限触发截断
        o.push(&gbk);
        let (text, truncation) = o.finish();
        let truncation = truncation.expect("volume output must be truncated");
        assert!(truncation.total_bytes > truncation.kept_bytes);
        // 截断后残余仍是可读中文（接缝至多个别 U+FFFD，不出现 û/ļ 式混杂乱码）
        assert!(text.contains("用户名"), "text was: {text}");
        assert!(!text.contains('û') && !text.contains('ļ'));
    }

    #[test]
    fn registry_same_script_rejected_different_scripts_share_limit() {
        let reg = ScriptRunRegistry::default();
        let id1 = Uuid::new_v4();
        let t1 = reg.try_register(id1, 7, 2).expect("first register");
        assert_eq!(
            reg.try_register(Uuid::new_v4(), 7, 2),
            Err(RegisterDenied::SameScriptRunning),
            "same script is single-flight"
        );

        let id2 = Uuid::new_v4();
        let t2 = reg
            .try_register(id2, 8, 2)
            .expect("different script may run");
        assert_eq!(
            reg.try_register(Uuid::new_v4(), 9, 2),
            Err(RegisterDenied::LimitReached),
        );

        // 取消按脚本：别的脚本的运行不受影响
        assert!(!reg.cancel_script(99));
        assert!(reg.cancel_script(7));
        assert!(t1.is_cancelled());
        assert!(!t2.is_cancelled());

        reg.unregister(&id1);
        let t3 = reg
            .try_register(Uuid::new_v4(), 7, 2)
            .expect("register after unregister");
        assert!(!t3.is_cancelled());

        reg.cancel_all();
        assert!(t2.is_cancelled() && t3.is_cancelled());
    }

    #[tokio::test]
    async fn join_limited_keeps_output_when_reader_aborted() {
        // 孙进程持有管道不退出的等价物：写端一直不关，reader 等不到 EOF
        let (mut writer, reader) = tokio::io::duplex(64);
        writer.write_all(b"before hang").await.expect("write");
        let out = new_output();
        let task = tokio::spawn(read_capped(
            reader,
            ScriptOutputStream::Stdout,
            None,
            Arc::clone(&out),
        ));

        assert_eq!(
            join_limited(task, out).await,
            ("before hang".to_string(), None)
        );
    }

    // ---- 集成测试（跨平台命令） ----

    fn base_opts(program: &str, args: &[&str], timeout: Duration) -> SpawnOptions {
        // 继承进程 env（与生产一致：service 侧 env 由进程 env 合并而来）。
        // cmd 解析 ping/findstr 等外部命令依赖 PATH，清空 env 会找不到可执行文件。
        let env: HashMap<String, String> = std::env::vars().collect();
        SpawnOptions {
            program: program.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
            raw_arg: None,
            cwd: std::env::temp_dir(),
            env,
            stdin_json: serde_json::json!({}),
            timeout,
            on_output: None,
        }
    }

    fn echo_cmd() -> (&'static str, Vec<&'static str>) {
        if cfg!(windows) {
            ("cmd", vec!["/c", "echo runner_ok"])
        } else {
            ("sh", vec!["-c", "echo runner_ok"])
        }
    }

    fn sleep_cmd() -> (&'static str, Vec<&'static str>) {
        if cfg!(windows) {
            ("cmd", vec!["/c", "ping -n 60 127.0.0.1"])
        } else {
            ("sleep", vec!["60"])
        }
    }

    fn stdin_echo_cmd() -> (&'static str, Vec<&'static str>) {
        if cfg!(windows) {
            ("cmd", vec!["/c", "findstr .*"])
        } else {
            ("cat", vec![])
        }
    }

    #[tokio::test]
    async fn spawns_and_collects_output() {
        let (prog, args) = echo_cmd();
        let out = spawn_and_stream(
            base_opts(prog, &args, Duration::from_secs(30)),
            CancellationToken::new(),
        )
        .await
        .expect("run echo");
        assert_eq!(out.exit_code, Some(0));
        assert_eq!(out.status, ScriptRunStatus::Completed);
        assert!(out.spawned);
        assert!(out.stdout.contains("runner_ok"));
    }

    #[tokio::test]
    async fn nonzero_exit_is_failed() {
        let out = spawn_and_stream(
            base_opts(
                if cfg!(windows) { "cmd" } else { "sh" },
                if cfg!(windows) {
                    &["/c", "exit 3"]
                } else {
                    &["-c", "exit 3"]
                },
                Duration::from_secs(30),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("run exit");
        assert_eq!(out.exit_code, Some(3));
        assert_eq!(out.status, ScriptRunStatus::Failed);
    }

    #[tokio::test]
    async fn spawn_failure_is_coded() {
        let err = spawn_and_stream(
            base_opts("definitely-not-a-program", &[], Duration::from_secs(5)),
            CancellationToken::new(),
        )
        .await
        .expect_err("missing program must fail");
        assert!(
            matches!(
                err,
                AppError::Coded {
                    code: "scripts.runtime_spawn_failed",
                    ..
                }
            ),
            "got: {err:?}"
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn raw_arg_keeps_inner_quotes_for_cmd() {
        // cmd /c 不认 argv 转义：带空格的路径靠整段原样传，内层引号才保得住
        let dir = crate::test_support::TempDir::new("runner-raw");
        let script = dir.join("a b").join("echo args.cmd");
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(&script, b"@echo [%1]\r\n").unwrap();

        let mut opts = base_opts("cmd", &["/d", "/s", "/c"], Duration::from_secs(30));
        // 与 languages::launch 的拼法一致：原样参数自带开头的分隔空格，接口不会再补
        opts.raw_arg = Some(format!(" \"\"{}\" \"x  y\"\"", script.display()));
        let out = spawn_and_stream(opts, CancellationToken::new())
            .await
            .expect("run raw arg");
        assert_eq!(
            out.status,
            ScriptRunStatus::Completed,
            "stdout: {:?} stderr: {:?}",
            out.stdout,
            out.stderr
        );
        assert!(
            out.stdout.contains("[\"x  y\"]"),
            "stdout: {:?}",
            out.stdout
        );
    }

    #[tokio::test]
    async fn cancel_before_spawn_returns_empty_cancelled() {
        let token = CancellationToken::new();
        token.cancel();
        let out = spawn_and_stream(
            base_opts("definitely-not-a-program", &[], Duration::from_secs(5)),
            token,
        )
        .await
        .expect("cancelled before spawn");
        assert_eq!(out.status, ScriptRunStatus::Cancelled);
        assert!(!out.spawned, "process never started");
        assert_eq!(out.exit_code, None);
        assert!(out.stdout.is_empty());
    }

    #[tokio::test]
    async fn cancellation_kills_long_process() {
        let (prog, args) = sleep_cmd();
        let token = CancellationToken::new();
        let t = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            t.cancel();
        });
        let started = std::time::Instant::now();
        let out = spawn_and_stream(base_opts(prog, &args, Duration::from_secs(60)), token)
            .await
            .expect("cancel sleep");
        assert_eq!(out.status, ScriptRunStatus::Cancelled);
        assert!(out.spawned);
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[tokio::test]
    async fn timeout_kills_and_reports_status() {
        let (prog, args) = sleep_cmd();
        let out = spawn_and_stream(
            base_opts(prog, &args, Duration::from_millis(300)),
            CancellationToken::new(),
        )
        .await
        .expect("timeout sleep");
        assert_eq!(out.status, ScriptRunStatus::TimedOut);
        // 超时是结构化状态，不再往 stderr 里写说明文字
        assert!(!out.stderr.contains("timed out"));
    }

    #[tokio::test]
    async fn stdin_json_reaches_child_typed() {
        let (prog, args) = stdin_echo_cmd();
        let mut opts = base_opts(prog, &args, Duration::from_secs(30));
        opts.stdin_json = serde_json::json!({"n": 10, "flag": false, "s": "hi"});
        let out = spawn_and_stream(opts, CancellationToken::new())
            .await
            .expect("stdin roundtrip");
        // 整数优先：10 而非 10.0
        assert!(
            out.stdout.contains("\"n\":10"),
            "stdout was: {}",
            out.stdout
        );
        assert!(out.stdout.contains("\"flag\":false"));
        assert!(out.stdout.contains("\"s\":\"hi\""));
    }

    #[tokio::test]
    async fn on_output_receives_decoded_chunks() {
        let (prog, args) = echo_cmd();
        let seen: Arc<Mutex<Vec<(ScriptOutputStream, String)>>> = Arc::default();
        let sink: OutputSink = {
            let seen = Arc::clone(&seen);
            Arc::new(move |stream, data| seen.lock().unwrap().push((stream, data.to_string())))
        };
        let mut opts = base_opts(prog, &args, Duration::from_secs(30));
        opts.on_output = Some(sink);
        let out = spawn_and_stream(opts, CancellationToken::new())
            .await
            .expect("run echo");
        // 流式回调收到的拼起来就是最终输出
        let seen = seen.lock().unwrap().clone();
        let streamed_stdout: String = seen
            .iter()
            .filter(|(s, _)| *s == ScriptOutputStream::Stdout)
            .map(|(_, d)| d.clone())
            .collect();
        assert_eq!(streamed_stdout, out.stdout);
        assert!(seen.iter().all(|(s, _)| *s == ScriptOutputStream::Stdout));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn volume_output_is_truncated_not_buffered() {
        // ~30000 * 41B ≈ 1.2MB：超过 head+tail 的 1MiB，验证截断幅度单独给出、文本不带标记
        let out = spawn_and_stream(
            base_opts(
                "cmd",
                &[
                    "/c",
                    "for /L %i in (1,1,30000) do @echo aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                ],
                Duration::from_secs(60),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("volume run");
        assert_eq!(out.exit_code, Some(0));
        let truncation = out
            .stdout_truncation
            .expect("volume stdout must be truncated");
        let cap = (OUTPUT_HEAD_CAP_BYTES + OUTPUT_TAIL_CAP_BYTES) as i64;
        assert!(truncation.kept_bytes <= cap, "{truncation:?}");
        assert!(
            truncation.total_bytes > truncation.kept_bytes,
            "{truncation:?}"
        );
        assert!(!out.stdout.contains("[truncated"));
        assert_eq!(out.stderr_truncation, None);
    }
}
