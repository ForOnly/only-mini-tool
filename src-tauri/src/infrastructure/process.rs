//! 子进程 spawn 统一封装：Windows GUI 父进程 spawn 控制台子进程必须显式
//! 抑制 console 分配——flags=0 时每次 spawn 都走「新分配 console（conhost）」
//! 路径（同时闪窗），高频分配/释放叠加 ConPTY 资源累积后会在 CSRSS/conhost
//! 初始化阶段间歇失败，子进程以 `STATUS_DLL_INIT_FAILED (0xC0000142)`
//! 终止（实测：终端会话存活期间 format 连续 4 次失败，exit=-1073741502）。
//! stdio 全管道时 `CREATE_NO_WINDOW` 无任何语义损失。
//!
//! 全部 spawn 点（脚本运行、一次性捕获、杀树）只经本模块启动子进程。

use std::collections::HashMap;
use std::ffi::OsString;
use std::process::{Output, Stdio};
use std::time::Duration;

use tokio::io::AsyncWriteExt;

/// Windows CREATE_NO_WINDOW。
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// tokio Command 版（runner / capture_once；creation_flags 为 tokio Windows 固有方法）。
#[cfg(windows)]
pub fn no_window(cmd: &mut tokio::process::Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn no_window(_cmd: &mut tokio::process::Command) {}

/// std Command 版（kill_tree 的 taskkill）。
#[cfg(windows)]
pub fn no_window_std(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn no_window_std(_cmd: &mut std::process::Command) {}

/// 一次性捕获的失败形态（调用方按场景映射文案）。
#[derive(Debug)]
pub enum CaptureError {
    Spawn(std::io::Error),
    Wait(std::io::Error),
    Timeout,
}

/// 一次性捕获：启动子进程、写完 stdin 即关闭、等结束并回收全部 stdout/stderr。
/// 供「一问一答」的轻量调用（格式化、解释器探测）共用——统一 `no_window` 与
/// `kill_on_drop`。不占脚本运行注册表；env 继承本进程。
/// `stdin` 为 None 时子进程 stdin 接 null。
/// 超时后随 future drop 只杀直接子进程，孙进程不在其列（这类调用不派生进程；
/// 需要杀树的长跑用 `scripts::runner::spawn_and_stream`）。
pub async fn capture_once(
    mut cmd: tokio::process::Command,
    stdin: Option<Vec<u8>>,
    timeout: Duration,
) -> Result<Output, CaptureError> {
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    no_window(&mut cmd);

    let mut child = cmd.spawn().map_err(CaptureError::Spawn)?;
    if let Some(bytes) = stdin {
        if let Some(mut pipe) = child.stdin.take() {
            // 写完 drop 即 EOF，读到 stdin 结束才退出的程序（black -）靠这个收尾
            let _ = pipe.write_all(&bytes).await;
        }
    }
    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(e)) => Err(CaptureError::Wait(e)),
        Err(_) => Err(CaptureError::Timeout),
    }
}

/// 进程环境快照，作脚本运行与 venv 创建的 env 底座。
/// 不用 `env::vars()`：它遇到非 Unicode 的键值会 panic，且 panic 发生在运行登记之后，
/// 登记清不掉，之后会一直提示已有脚本在运行。这种键值按有损转换保留并记 warn。
pub fn process_env() -> HashMap<String, String> {
    std::env::vars_os()
        .map(|(key, value)| (env_string(key), env_string(value)))
        .collect()
}

fn env_string(raw: OsString) -> String {
    raw.into_string().unwrap_or_else(|bad| {
        let lossy = bad.to_string_lossy().into_owned();
        tracing::warn!("[process] env entry is not valid Unicode, converted lossily: {lossy}");
        lossy
    })
}

/// 杀进程树：Windows `taskkill /T /F`；Unix SIGKILL（TERM 可被忽略）。
/// 同步阻塞（taskkill 需数十到数百毫秒）：async 上下文经 `spawn_blocking` 调用，
/// 持锁的调用方须放到锁外。快照后新生的孙进程存在枚举竞态，
/// 调用方的 `kill_on_drop` 是最后保底（只杀直接子进程）。
pub fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid else { return };
    #[cfg(windows)]
    {
        let mut kill = std::process::Command::new("taskkill");
        kill.args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // taskkill 自身也是控制台进程——同样抑制 console 分配（防闪窗）
        no_window_std(&mut kill);
        let _ = kill.status();
    }
    #[cfg(unix)]
    {
        let _ = std::process::Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_no_window_flag_value() {
        // Windows SDK 常量防手滑
        assert_eq!(CREATE_NO_WINDOW, 0x0800_0000);
    }

    #[test]
    fn env_string_converts_invalid_unicode_lossily() {
        #[cfg(windows)]
        let raw = {
            use std::os::windows::ffi::OsStringExt;
            // 孤立的 UTF-16 代理项
            OsString::from_wide(&[0x61, 0xD800, 0x62])
        };
        #[cfg(unix)]
        let raw = {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec(vec![0x61, 0xFF, 0x62])
        };
        assert_eq!(env_string(raw), "a\u{FFFD}b");
        assert_eq!(env_string("ok".into()), "ok");
    }

    fn shell(line: &str) -> tokio::process::Command {
        let mut cmd = tokio::process::Command::new(if cfg!(windows) { "cmd" } else { "sh" });
        if cfg!(windows) {
            cmd.args(["/c", line]);
        } else {
            cmd.args(["-c", line]);
        }
        cmd
    }

    fn sleep_cmd() -> tokio::process::Command {
        // 直接起长跑进程，不经 cmd /c 包装：超时后 kill_on_drop 只杀直接子进程，
        // 包装出来的孙进程会占着管道拖住测试运行时收尾
        if cfg!(windows) {
            let mut cmd = tokio::process::Command::new("ping");
            cmd.args(["-n", "60", "127.0.0.1"]);
            cmd
        } else {
            let mut cmd = tokio::process::Command::new("sleep");
            cmd.arg("60");
            cmd
        }
    }

    #[tokio::test]
    async fn capture_once_collects_output_without_stdin() {
        let out = capture_once(shell("echo capture_ok"), None, Duration::from_secs(30))
            .await
            .expect("capture");
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("capture_ok"));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn capture_once_writes_stdin_then_closes() {
        // findstr 逐行回显 stdin，收到 EOF 才结束：验证写完即关管道
        let out = capture_once(
            shell("findstr .*"),
            Some(b"ping\n".to_vec()),
            Duration::from_secs(30),
        )
        .await
        .expect("capture");
        assert!(String::from_utf8_lossy(&out.stdout).contains("ping"));
    }

    #[tokio::test]
    async fn capture_once_times_out() {
        let err = capture_once(sleep_cmd(), None, Duration::from_millis(300))
            .await
            .expect_err("must time out");
        assert!(matches!(err, CaptureError::Timeout));
    }

    #[tokio::test]
    async fn capture_once_reports_spawn_failure() {
        let err = capture_once(
            tokio::process::Command::new("definitely-not-a-real-program-xyz"),
            None,
            Duration::from_secs(5),
        )
        .await
        .expect_err("missing program must fail");
        assert!(matches!(err, CaptureError::Spawn(_)));
    }
}
