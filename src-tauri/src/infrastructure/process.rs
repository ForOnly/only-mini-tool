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
/// `stdin` 为 None 时子进程 stdin 接 null。写 stdin 也在超时之内：子进程不读 stdin
/// 又不退出时写入会永久阻塞。超时后随 future drop 只杀直接子进程，孙进程不在其列
/// （这类调用不派生进程；需要杀树的长跑用 `scripts::runner::spawn_and_stream`）。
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
    let io = async {
        if let Some(bytes) = stdin {
            if let Some(mut pipe) = child.stdin.take() {
                // 写完 drop 即 EOF，读到 stdin 结束才退出的程序（black -）靠这个收尾；
                // 子进程提前退出导致管道断开是常态，不当作捕获失败
                let _ = pipe.write_all(&bytes).await;
            }
        }
        child.wait_with_output().await
    };
    match tokio::time::timeout(timeout, io).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(e)) => Err(CaptureError::Wait(e)),
        Err(_) => Err(CaptureError::Timeout),
    }
}

/// 进程环境快照，作脚本运行、探测的 env 底座。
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

/// 不区分大小写的覆盖：命中已有键就换成调用方的写法和新值。
/// Windows 环境变量名不区分，脚本里的 `PATH` 要顶掉继承的 `Path`；两者并存时 Command
/// 取哪个取决于遍历顺序，结果随机。
pub fn set_env(env: &mut HashMap<String, String>, key: &str, value: &str) {
    let existing = env.keys().find(|k| k.eq_ignore_ascii_case(key)).cloned();
    if let Some(old) = existing {
        env.remove(&old);
    }
    env.insert(key.to_string(), value.to_string());
}

/// env 未设 `key`（大小写不敏感）时注入默认值；进程、全局、脚本任一层显式设置则尊重原值。
/// 大小写不敏感检查避免 Windows env block 产生仅大小写不同的重复键。
pub fn default_env(env: &mut HashMap<String, String>, key: &str, value: &str) {
    let unset = !env.keys().any(|k| k.eq_ignore_ascii_case(key));
    if unset {
        env.insert(key.to_string(), value.to_string());
    }
}

/// 把目录前插到 PATH 最前面。PATH 没设过也能前插，不留多余的分隔符。
pub fn prepend_path(env: &mut HashMap<String, String>, dir: &std::path::Path) {
    let path_key = env
        .keys()
        .find(|k| k.eq_ignore_ascii_case("PATH"))
        .cloned()
        .unwrap_or_else(|| "PATH".to_string());
    let base = env.get(&path_key).map(String::as_str).unwrap_or("");
    let dir = dir.to_string_lossy();
    let path = if base.is_empty() {
        dir.into_owned()
    } else {
        let sep = if cfg!(windows) { ";" } else { ":" };
        format!("{dir}{sep}{base}")
    };
    set_env(env, &path_key, &path);
}

/// 子进程输出解码：UTF-8 优先，非 UTF-8 回退 GB18030（GBK/GB2319 超集，ASCII 透明）。
///
/// 中文 Windows 上 Python <3.15 的管道 stdio 编码是 cp936（PEP 686 前的默认），
/// PowerShell 两个版本写管道也用控制台代码页；GBK 字节经 `from_utf8_lossy` 会变
/// U+FFFD 混杂偶发有效对的乱码。
/// 已知限制：混合编码流（GBK 输出混入子进程 UTF-8 原始字节）会被整体按
/// GB18030 解码，UTF-8 段因此损坏——个人工具不做逐段探测。
pub fn decode_output(bytes: &[u8]) -> String {
    match String::from_utf8(bytes.to_vec()) {
        Ok(text) => text,
        Err(_) => encoding_rs::GB18030.decode(bytes).0.into_owned(),
    }
}

/// PATH 上找到的第一个可执行文件（手工扫描，不 spawn：GUI 进程 spawn 会闪控制台窗）。
pub fn first_on_path(file: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(file))
        .find(|candidate| candidate.is_file())
}

/// Git 自带的 bash.exe：从 git.exe 的位置往上找 Git 安装目录（`cmd\git.exe` 或
/// `mingw64\bin\git.exe`）。PATH 上的 bash 可能是 WSL 的启动器，进去后看不到 Windows 路径。
pub fn git_bash() -> Option<std::path::PathBuf> {
    let mut dir = first_on_path("git.exe")?.parent()?.to_path_buf();
    for _ in 0..4 {
        for candidate in [
            dir.join("bin").join("bash.exe"),
            dir.join("usr").join("bash.exe"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        dir = dir.parent()?.to_path_buf();
    }
    None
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
    async fn capture_once_times_out_when_stdin_is_never_read() {
        // 子进程只睡不读 stdin：超过管道缓冲的写入卡住不返回，写也得跟着整体超时
        let err = capture_once(
            sleep_cmd(),
            Some(vec![b'x'; 1024 * 1024]),
            Duration::from_millis(500),
        )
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

    #[test]
    fn prepend_path_and_default_env_follow_windows_env_rules() {
        let mut env = HashMap::from([("Path".to_string(), "C:\\Windows".to_string())]);
        prepend_path(&mut env, std::path::Path::new(r"D:\tools"));
        let sep = if cfg!(windows) { ";" } else { ":" };
        assert_eq!(env["Path"], format!(r"D:\tools{sep}C:\Windows"));

        // PATH 没设过也能前插，不留多余的分隔符
        let mut env = HashMap::new();
        prepend_path(&mut env, std::path::Path::new(r"D:\tools"));
        assert_eq!(env["PATH"], r"D:\tools");

        // 任意大小写的显式设置都算设过，默认值不覆盖
        let mut env = HashMap::from([("virtual_env".to_string(), "custom".to_string())]);
        default_env(&mut env, "VIRTUAL_ENV", "x");
        assert_eq!(env.len(), 1);
        assert_eq!(env["virtual_env"], "custom");
    }
}
