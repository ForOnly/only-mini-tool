//! Shell 探测与 spawn 配置（终端专用）。
//!
//! 与 runner.rs 的管道执行刻意相反：终端全量继承系统环境 + 追加覆盖
//! （venv 激活即 env 注入，不执行任何 Activate.ps1/activate.bat——
//! 绕开 ExecutionPolicy 与路径转义两类坑）。

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use portable_pty::CommandBuilder;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellKind {
    Pwsh,
    Powershell,
    Cmd,
    Custom(PathBuf),
}

impl ShellKind {
    /// 展示/记录用标签。
    pub fn label(&self) -> String {
        match self {
            Self::Pwsh => "pwsh".into(),
            Self::Powershell => "powershell".into(),
            Self::Cmd => "cmd".into(),
            Self::Custom(path) => path.to_string_lossy().into_owned(),
        }
    }
}

/// 自动探测：PATH 手工扫描 pwsh → powershell → cmd
/// （不 spawn where.exe——GUI 进程 spawn 会闪控制台窗）。
#[cfg(windows)]
pub fn detect_shell() -> ShellKind {
    let Some(path_var) = std::env::var_os("PATH") else {
        return ShellKind::Cmd;
    };
    for dir in std::env::split_paths(&path_var) {
        if dir.join("pwsh.exe").is_file() {
            return ShellKind::Pwsh;
        }
    }
    for dir in std::env::split_paths(&path_var) {
        if dir.join("powershell.exe").is_file() {
            return ShellKind::Powershell;
        }
    }
    ShellKind::Cmd
}

#[cfg(unix)]
pub fn detect_shell() -> ShellKind {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    ShellKind::Custom(PathBuf::from(shell))
}

/// 解析载荷里的 shell 请求："pwsh"/"powershell"/"cmd" 直映射，其余视作可执行路径。
pub fn parse_shell_request(request: &str) -> ShellKind {
    match request.trim().to_ascii_lowercase().as_str() {
        "pwsh" => ShellKind::Pwsh,
        "powershell" => ShellKind::Powershell,
        "cmd" => ShellKind::Cmd,
        other => ShellKind::Custom(PathBuf::from(other)),
    }
}

pub struct ShellSpawn {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// shell 启动命令与参数：编码统一 + venv 徽标提示符经**启动参数**注入
/// （零 stdin 写入 = 零回显、零 400ms 拼接竞态）。
/// PowerShell 系用 `-EncodedCommand`（base64 UTF-16LE，彻底绕开引号/花括号
/// 转义）；cmd 用 `/k`（命令本身不回显）。`badge` 是 venv 型运行时的名称，
/// None 表示不动提示符。
pub fn spawn_command(kind: &ShellKind, badge: Option<&str>) -> ShellSpawn {
    match kind {
        ShellKind::Pwsh => ShellSpawn {
            program: PathBuf::from("pwsh.exe"),
            args: ps_args(badge),
        },
        ShellKind::Powershell => ShellSpawn {
            program: PathBuf::from("powershell.exe"),
            args: ps_args(badge),
        },
        ShellKind::Cmd => ShellSpawn {
            program: PathBuf::from("cmd.exe"),
            args: vec!["/k".into(), "@chcp 65001>nul".into()],
        },
        ShellKind::Custom(path) => ShellSpawn {
            program: path.clone(),
            args: vec![],
        },
    }
}

fn ps_args(badge: Option<&str>) -> Vec<String> {
    vec![
        "-NoLogo".into(),
        "-NoExit".into(),
        "-EncodedCommand".into(),
        encode_ps_bootstrap(badge),
    ]
}

/// PowerShell 引导脚本（编码统一 + venv 徽标提示符 + 解释器偏离提示）。
/// InputEncoding 在输入已重定向的场景会抛异常——try/catch 包裹（已知怪癖）。
/// 已知残余：用户 profile 仍先执行，可能覆盖编码或 PATH（应用层不静改 profile 或 PATH）；
/// 仅在启动时做一次只读检测，若 `python` 实际未落到当前 venv 则打印提示与按路径装包命令。
fn ps_bootstrap(badge: Option<&str>) -> String {
    let mut script = String::from(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8\ntry{[Console]::InputEncoding=[Text.Encoding]::UTF8}catch{}",
    );
    if let Some(name) = badge {
        // 名称先落进单引号字面量（单引号翻倍）：运行时名称是自由文本，
        // 直接拼进双引号串的话，`$x`、反引号会被当表达式求值
        script.push_str(&format!(
            "\n$badge = '{}'\nfunction global:prompt {{ \"($badge) $($PWD)> \" }}",
            name.replace('\'', "''")
        ));
        // 子作用域只读检测：不留临时变量、不动 PATH；仅当路径不直接命中时才调解释器确认
        // （区分 mise shim 转发与真实劫持），且跳过 WindowsApps 防弹商店别名。
        script.push_str(
            r#"
& {
  if (-not $env:VIRTUAL_ENV) { return }
  try {
    $expected = [IO.Path]::GetFullPath((Join-Path $env:VIRTUAL_ENV 'Scripts\python.exe'))
    if (-not (Test-Path -LiteralPath $expected)) { return }
    $cmd = Get-Command python -ErrorAction SilentlyContinue | Select-Object -First 1
    $actual = $null
    if ($null -ne $cmd) {
      if ($cmd.CommandType -eq 'Application') {
        $src = [IO.Path]::GetFullPath($cmd.Source)
        if ($src -eq $expected) { return }
        $actual = $src
        if ($src -notlike '*\WindowsApps\python.exe') {
          try {
            $exe = @($null | & $src -S -c 'import sys; print(sys.executable)' 2>$null) | Select-Object -Last 1
            if ($exe -and ([IO.Path]::GetFullPath("$exe".Trim()) -eq $expected)) { return }
          } catch {}
          $global:LASTEXITCODE = 0
        }
      } elseif ($cmd.CommandType -eq 'Alias') {
        $actual = "Alias ($($cmd.Definition))"
      } else {
        $actual = "$($cmd.CommandType) $($cmd.Name)"
      }
    }
    $shown = if ($actual) { $actual } else { '(未找到)' }
    Write-Host "[提示] 当前 python 指向 $shown，并非虚拟环境 $badge（可能被 PowerShell 配置改写了 PATH）。" -ForegroundColor Yellow
    Write-Host '当前环境装包：& "$env:VIRTUAL_ENV\Scripts\python.exe" -m pip install <包名>' -ForegroundColor Yellow
  } catch {}
}"#,
        );
    }
    script
}

/// UTF-16LE + Base64 编码（-EncodedCommand 载荷格式）。
pub fn encode_ps_bootstrap(badge: Option<&str>) -> String {
    let script = ps_bootstrap(badge);
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// 全量继承当前进程环境，再叠加覆盖项（显式继承不依赖 CommandBuilder 的默认语义）。
pub fn build_command(
    spawn: &ShellSpawn,
    cwd: &Path,
    env_overlay: &HashMap<String, String>,
) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(&spawn.program);
    for arg in &spawn.args {
        cmd.arg(arg);
    }
    cmd.cwd(cwd);
    for (key, value) in std::env::vars_os() {
        cmd.env(key, value);
    }
    for (key, value) in env_overlay {
        cmd.env(key, value);
    }
    cmd
}

/// 运行时给终端的 env 覆盖项（注入式激活核心）：程序目录前插 PATH；程序在 venv 里时
/// 再加 `VIRTUAL_ENV`、`PYTHONUTF8=1` 和 cmd 的 `PROMPT` 徽标
/// （PowerShell 的徽标由启动参数里的 prompt 函数实现，见 encode_ps_bootstrap）。
/// 这些键直接盖掉载荷里的同名项：venv 要真的生效，不能被载荷里的 VIRTUAL_ENV 带偏。
/// 纯函数版（可单测）：基于给定 PATH 组装。
pub fn runtime_env_with_path(
    program_dir: &Path,
    venv_root: Option<&Path>,
    runtime_name: &str,
    base_path: &OsStr,
) -> HashMap<String, String> {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let path = format!(
        "{}{sep}{}",
        program_dir.to_string_lossy(),
        base_path.to_string_lossy()
    );
    let mut env = HashMap::from([("PATH".to_string(), path)]);
    if let Some(root) = venv_root {
        env.insert(
            "VIRTUAL_ENV".to_string(),
            root.to_string_lossy().into_owned(),
        );
        env.insert("PYTHONUTF8".to_string(), "1".to_string());
        // cmd 启动时读取 PROMPT 环境变量；PowerShell 忽略之（其提示符走 prompt 函数）
        env.insert("PROMPT".to_string(), format!("({runtime_name}) $P$G"));
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_env_prepends_program_dir_and_activates_venv() {
        let base = OsStr::new(r"C:\Windows\System32;C:\Windows");
        let sep = if cfg!(windows) { ";" } else { ":" };
        let env = runtime_env_with_path(
            Path::new(r"D:\ws\.venv\Scripts"),
            Some(Path::new(r"D:\ws\.venv")),
            ".venv",
            base,
        );
        assert_eq!(env.get("VIRTUAL_ENV").unwrap(), r"D:\ws\.venv");
        assert_eq!(
            env.get("PATH").unwrap().as_str(),
            format!(r"D:\ws\.venv\Scripts{sep}C:\Windows\System32;C:\Windows")
        );
        assert!(env.get("PROMPT").unwrap().starts_with("(.venv) "));
        assert_eq!(env.get("PYTHONUTF8").unwrap(), "1");

        // 不在 venv 里的运行时只前插程序目录：不碰 VIRTUAL_ENV、提示符和编码
        let plain = runtime_env_with_path(Path::new(r"D:\tools\node"), None, "node", base);
        assert_eq!(
            plain.get("PATH").unwrap().as_str(),
            format!(r"D:\tools\node{sep}C:\Windows\System32;C:\Windows")
        );
        assert_eq!(plain.len(), 1);
    }

    #[test]
    fn parse_shell_request_variants() {
        assert_eq!(parse_shell_request("pwsh"), ShellKind::Pwsh);
        assert_eq!(parse_shell_request("PowerShell"), ShellKind::Powershell);
        assert_eq!(parse_shell_request("cmd"), ShellKind::Cmd);
        assert_eq!(
            parse_shell_request(r"C:\bin\git-bash.exe"),
            ShellKind::Custom(PathBuf::from(r"C:\bin\git-bash.exe"))
        );
    }

    #[test]
    fn spawn_command_uses_launch_args() {
        let ps = spawn_command(&ShellKind::Pwsh, None);
        assert_eq!(ps.args[0], "-NoLogo");
        assert_eq!(ps.args[1], "-NoExit");
        assert_eq!(ps.args[2], "-EncodedCommand");
        // cmd 走 /k，无 stdin 注入
        let cmd = spawn_command(&ShellKind::Cmd, Some("dev"));
        assert_eq!(cmd.args, vec!["/k", "@chcp 65001>nul"]);
        // custom 不注入
        assert!(spawn_command(&ShellKind::Custom(PathBuf::from("sh")), None)
            .args
            .is_empty());
    }

    #[test]
    fn ps_bootstrap_encoding_roundtrip() {
        use base64::Engine as _;
        for badge in [
            None,
            Some("dev"),
            Some("a-b_9"),
            Some("it's"),
            Some(r#"`x$(y)""#),
        ] {
            let encoded = encode_ps_bootstrap(badge);
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(&encoded)
                .expect("valid base64");
            // UTF-16LE 解回
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            let script = String::from_utf16(&units).expect("utf-16 roundtrip");
            assert!(script.contains("[Console]::OutputEncoding=[Text.Encoding]::UTF8"));
            assert!(script.contains("[Console]::InputEncoding"));
            match badge {
                Some(name) => {
                    // 名称只以单引号字面量出现（单引号翻倍），不会被当成表达式求值
                    let literal = format!("$badge = '{}'", name.replace('\'', "''"));
                    assert!(
                        script.contains(&format!("{literal}\nfunction global:prompt")),
                        "badge literal before prompt function: {literal}"
                    );
                    assert!(script.contains("\"($badge) $($PWD)> \""));
                    assert!(
                        script.contains("并非虚拟环境 $badge"),
                        "venv mismatch notice mentions the badge"
                    );
                    assert!(
                        script.contains(r#"$env:VIRTUAL_ENV\Scripts\python.exe"#),
                        "venv mismatch notice includes direct python command"
                    );
                }
                None => {
                    assert!(!script.contains("function global:prompt"));
                    assert!(!script.contains("VIRTUAL_ENV"));
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn ps_bootstrap_warns_only_when_python_misses_venv() {
        let base = std::env::temp_dir().join(format!("omt-ps-hint-{}", uuid::Uuid::new_v4()));
        let venv = base.join("demo-venv");
        let venv_scripts = venv.join("Scripts");
        let hijacker = base.join("hijacker");
        std::fs::create_dir_all(&venv_scripts).unwrap();
        std::fs::create_dir_all(&hijacker).unwrap();
        std::fs::write(venv_scripts.join("python.exe"), b"").unwrap();
        std::fs::write(hijacker.join("python.exe"), b"").unwrap();

        let encoded = encode_ps_bootstrap(Some("demo"));
        let run = |path_var: &str| {
            let out = std::process::Command::new("powershell.exe")
                .args(["-NoLogo", "-NoProfile", "-EncodedCommand", &encoded])
                .env("VIRTUAL_ENV", &venv)
                .env("PATH", path_var)
                .output()
                .expect("run powershell.exe");
            assert!(out.status.success(), "powershell exited non-zero");
            String::from_utf8_lossy(&out.stdout).into_owned()
        };

        let sys_path = std::env::var("PATH").unwrap_or_default();
        let clean_out = run(&format!("{};{sys_path}", venv_scripts.display()));
        let hijacked_out = run(&format!(
            "{};{};{sys_path}",
            hijacker.display(),
            venv_scripts.display()
        ));
        let _ = std::fs::remove_dir_all(&base);

        assert!(
            clean_out.trim().is_empty(),
            "expected silence when venv python is first, got: {clean_out}"
        );
        assert!(
            hijacked_out.contains("[提示]") && hijacked_out.contains("并非虚拟环境 demo"),
            "expected mismatch hint, got: {hijacked_out}"
        );
        // 只比对结尾：GetFullPath 会把 8.3 短路径展开成长路径（GitHub 的 Windows runner 上 TEMP 就是短路径），
        // temp_dir() 拼出来的完整路径和提示里打印的对不上
        assert!(
            hijacked_out.contains(r"hijacker\python.exe"),
            "expected hijacker path in hint, got: {hijacked_out}"
        );
        assert!(
            hijacked_out.contains(r#"$env:VIRTUAL_ENV\Scripts\python.exe"#),
            "expected direct command in hint, got: {hijacked_out}"
        );
    }
}
