//! 全局快捷键的写法校验。

use std::str::FromStr;

use tauri_plugin_global_shortcut::Shortcut;

use crate::errors::AppError;

/// 校验快捷键写法并返回规范形式（修饰键在前、主键在后，如 `control+alt+Space`）。
/// 解析用的是注册快捷键的同一个解析器，这里认的写法注册时一定认。
/// 至少要有一个修饰键：不带修饰键的按键会在所有应用里被抢走。
pub fn normalize_hotkey(raw: &str) -> Result<String, AppError> {
    let raw = raw.trim();
    let parsed = Shortcut::from_str(raw).map_err(|_| AppError::coded("app.hotkey_invalid", raw))?;
    if parsed.mods.is_empty() {
        return Err(AppError::coded("app.hotkey_needs_modifier", raw));
    }
    Ok(parsed.to_string())
}

#[cfg(test)]
mod tests {
    use super::normalize_hotkey;
    use crate::errors::AppError;

    #[test]
    fn hotkeys_are_normalized_to_the_canonical_form() {
        assert_eq!(
            normalize_hotkey(" Ctrl+Alt+Space ").unwrap(),
            "control+alt+Space"
        );
        assert_eq!(normalize_hotkey("Shift+F5").unwrap(), "shift+F5");
        assert_eq!(normalize_hotkey("cmdorctrl+KeyK").unwrap(), "control+KeyK");
    }

    #[test]
    fn hotkeys_without_a_modifier_or_with_an_unknown_key_are_rejected() {
        assert_eq!(code_of(normalize_hotkey("Q")), "app.hotkey_needs_modifier");
        assert_eq!(code_of(normalize_hotkey("Ctrl+Nope")), "app.hotkey_invalid");
        assert_eq!(code_of(normalize_hotkey("")), "app.hotkey_invalid");
    }

    fn code_of(result: Result<String, AppError>) -> &'static str {
        match result {
            Err(AppError::Coded { code, .. }) => code,
            other => panic!("unexpected result: {other:?}"),
        }
    }
}
