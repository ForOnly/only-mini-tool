//! 开机自启：当前用户的 Run 注册表项。只有安装版用（见 `commands::is_installed_build`）。

use std::path::Path;

use crate::errors::AppError;

const RUN_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
/// 任务管理器「启动应用」页的开关状态：用户在那里关掉后，Run 项还在但不会生效
const STARTUP_APPROVED_KEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE_NAME: &str = env!("CARGO_PKG_NAME");
/// 开机自启带上它：只建托盘图标，不显示主窗口
pub const AUTOSTART_ARG: &str = "--autostart";

/// Run 项里的命令行。路径带引号：安装目录或用户目录可能有空格
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe.display())
}

/// 当前可执行文件对应的自启命令行
pub fn current_command() -> Result<String, AppError> {
    std::env::current_exe()
        .map(|exe| command_line(&exe))
        .map_err(|e| AppError::InternalError {
            message: format!("current exe: {e}"),
        })
}

#[cfg(windows)]
mod platform {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
    use winreg::{RegKey, RegValue};

    use crate::errors::AppError;

    use super::{RUN_KEY, STARTUP_APPROVED_KEY, VALUE_NAME};

    /// StartupApproved 的「已启用」；置过这个值，任务管理器里才不会再把它当成被用户禁用的项
    const APPROVED_ENABLED: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

    fn failed(action: &str, error: std::io::Error) -> AppError {
        AppError::coded("app.autostart_failed", format!("{action}: {error}"))
    }

    fn run_key() -> std::io::Result<RegKey> {
        RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey_with_flags(RUN_KEY, KEY_READ | KEY_SET_VALUE)
            .map(|(key, _)| key)
    }

    /// 系统里的自启项是否就是这一条命令：值在、没被任务管理器禁用、指向当前可执行文件
    pub fn is_enabled(expected: &str) -> Result<bool, AppError> {
        let key = run_key().map_err(|e| failed("open Run key", e))?;
        let value: String = match key.get_value(VALUE_NAME) {
            Ok(value) => value,
            Err(ref e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(failed("read Run value", e)),
        };
        if !value.eq_ignore_ascii_case(expected) {
            return Ok(false);
        }
        // 这个键不是每台机器都有：没有就说明没人在任务管理器里动过它
        let approved = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(STARTUP_APPROVED_KEY, KEY_READ)
            .ok();
        if let Some(key) = approved {
            match key.get_raw_value(VALUE_NAME) {
                Ok(value) => {
                    // 首字节 3 = 被禁用，2 / 6 = 启用
                    if value.bytes.first() == Some(&3) {
                        return Ok(false);
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(failed("read StartupApproved value", e)),
            }
        }
        Ok(true)
    }

    pub fn enable(expected: &str) -> Result<(), AppError> {
        let key = run_key().map_err(|e| failed("open Run key", e))?;
        key.set_value(VALUE_NAME, &expected)
            .map_err(|e| failed("write Run value", e))?;
        let _ = write_approved(APPROVED_ENABLED.to_vec());
        Ok(())
    }

    pub fn disable() -> Result<(), AppError> {
        let key = run_key().map_err(|e| failed("open Run key", e))?;
        match key.delete_value(VALUE_NAME) {
            Ok(()) => {}
            Err(ref e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(failed("delete Run value", e)),
        }
        Ok(())
    }

    /// StartupApproved 写不进去不算失败：Run 项已经生效，这里只是让任务管理器的显示跟上
    fn write_approved(bytes: Vec<u8>) -> std::io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey_with_flags(STARTUP_APPROVED_KEY, KEY_SET_VALUE)?;
        key.set_raw_value(
            VALUE_NAME,
            &RegValue {
                vtype: winreg::enums::REG_BINARY,
                bytes,
            },
        )
    }
}

#[cfg(not(windows))]
mod platform {
    use crate::errors::AppError;

    fn unsupported() -> AppError {
        AppError::coded(
            "app.autostart_failed",
            "autostart is only supported on Windows",
        )
    }

    pub fn is_enabled(_expected: &str) -> Result<bool, AppError> {
        Ok(false)
    }

    pub fn enable(_expected: &str) -> Result<(), AppError> {
        Err(unsupported())
    }

    pub fn disable() -> Result<(), AppError> {
        Ok(())
    }
}

pub use platform::{disable, enable, is_enabled};

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::command_line;

    #[test]
    fn command_line_quotes_the_exe_path_and_appends_the_flag() {
        let line = command_line(Path::new(
            r"C:\Users\张 三\AppData\Local\only-mini-tool\app.exe",
        ));
        assert_eq!(
            line,
            "\"C:\\Users\\张 三\\AppData\\Local\\only-mini-tool\\app.exe\" --autostart"
        );
    }
}
