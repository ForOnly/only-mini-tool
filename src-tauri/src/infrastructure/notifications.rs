//! 系统通知的身份与开关状态。通知插件在桌面端恒报「已授权」，系统里认不认这个身份、关没关，
//! 只能自己读写注册表。

#[cfg(windows)]
mod platform {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
    use winreg::RegKey;

    /// 「通知」页的总开关；没有这个值就是开着
    const PUSH_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
    /// 各应用一项，子键名是应用的 AppUserModelID
    const APP_KEY_PREFIX: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\";
    /// 通知插件对从 target\debug、target\release 里跑的 exe 不带应用标识，通知落在 Windows PowerShell 名下
    const POWERSHELL_APP_ID: &str =
        r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";

    /// 这个键下的 DWORD 是不是 0。读不到键、读不到值都按没关算：这里只给设置页一句提示用
    fn is_off(subkey: String, value: &str) -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(subkey, KEY_READ)
            .ok()
            .and_then(|key| key.get_value::<u32, _>(value).ok())
            == Some(0)
    }

    /// 通知挂在哪个身份上发出去，规则照通知插件来
    fn toast_identity(identifier: &str) -> String {
        let dir = tauri::utils::platform::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.display().to_string()));
        match dir {
            Some(dir) if dir.ends_with(r"\target\debug") || dir.ends_with(r"\target\release") => {
                POWERSHELL_APP_ID.to_string()
            }
            _ => identifier.to_string(),
        }
    }

    pub fn system_enabled(identifier: &str) -> bool {
        !is_off(PUSH_KEY.to_string(), "ToastEnabled")
            && !is_off(
                format!("{APP_KEY_PREFIX}{}", toast_identity(identifier)),
                "Enabled",
            )
    }

    /// 没安装过的构建（便携版）没有带应用标识的快捷方式，系统不认识这个身份，它的通知会被静默丢掉。
    /// 在注册表里给这个身份登记显示名，图标用系统默认的；显示名没变就不写
    pub fn register_identity(identifier: &str, display_name: &str) -> std::io::Result<()> {
        // 通知不挂在这个身份下的构建（开发版落在 PowerShell 名下）没什么可登记的
        if toast_identity(identifier) != identifier {
            return Ok(());
        }
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey_with_flags(
            format!("Software\\Classes\\AppUserModelId\\{identifier}"),
            KEY_READ | KEY_SET_VALUE,
        )?;
        let current: Option<String> = key.get_value("DisplayName").ok();
        if current.as_deref() != Some(display_name) {
            key.set_value("DisplayName", &display_name)?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn system_enabled(_identifier: &str) -> bool {
        true
    }

    pub fn register_identity(_identifier: &str, _display_name: &str) -> std::io::Result<()> {
        Ok(())
    }
}

pub use platform::{register_identity, system_enabled};
