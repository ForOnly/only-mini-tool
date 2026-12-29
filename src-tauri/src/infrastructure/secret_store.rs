//! 旧版本把 OCR 密码字段存在 OS 凭据库（Windows Credential Manager 等）里。
//! 现在密钥存在数据库里，这里只负责启动时把存量密钥读走、把条目清掉。
//! 测试构建里换成进程内的内存实现：单元测试不碰系统凭据库。

use std::sync::OnceLock;

use crate::errors::AppError;

/// 服务名带上应用标识之前所有版本用的服务名
const LEGACY_SERVICE: &str = "only-mini-tool";
/// 一直用这个标识的实例（正式环境、同标识的开发实例）沿用旧服务名，旧密钥就在那里。
/// 换标识起的实例（隔离调试、测试）各用各的服务名：旧服务名不分实例，它们要是也从那里
/// 读写，全新库上的密钥清理、启动时的迁移都会动到正式环境的密钥
const LEGACY_IDENTIFIER: &str = "com.onlyminitool.app";

/// 启动时由 `init` 定下，之后不变
static IDENTIFIER: OnceLock<String> = OnceLock::new();

pub fn init(identifier: &str) {
    let _ = IDENTIFIER.set(identifier.to_string());
}

fn service_name(identifier: &str) -> String {
    if identifier == LEGACY_IDENTIFIER {
        LEGACY_SERVICE.to_string()
    } else {
        format!("{LEGACY_SERVICE}/{identifier}")
    }
}

/// 当前实例的旧密钥存在哪个服务名下
fn service() -> Result<String, AppError> {
    IDENTIFIER
        .get()
        .map(|identifier| service_name(identifier))
        .ok_or_else(|| AppError::InternalError {
            message: "secret store used before init".to_string(),
        })
}

/// 凭据条目的最小接口：真正的实现走系统 keyring，测试里换成内存实现
trait Entry {
    fn get(&self) -> Result<Option<String>, AppError>;
    fn delete(&self) -> Result<(), AppError>;
}

#[cfg(not(test))]
mod os {
    use super::Entry;
    use crate::errors::AppError;

    pub(super) struct KeyringEntry {
        inner: keyring::Entry,
        key: String,
    }

    impl KeyringEntry {
        pub(super) fn new(service: &str, key: &str) -> Result<Self, AppError> {
            keyring::Entry::new(service, key)
                .map(|inner| KeyringEntry {
                    inner,
                    key: key.to_string(),
                })
                .map_err(|error| AppError::InternalError {
                    message: format!("keyring entry failed for {key}: {error}"),
                })
        }
    }

    impl Entry for KeyringEntry {
        fn get(&self) -> Result<Option<String>, AppError> {
            match self.inner.get_password() {
                Ok(value) => Ok(Some(value)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(AppError::InternalError {
                    message: format!("keyring get failed for {}: {error}", self.key),
                }),
            }
        }

        fn delete(&self) -> Result<(), AppError> {
            match self.inner.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(AppError::InternalError {
                    message: format!("keyring delete failed for {}: {error}", self.key),
                }),
            }
        }
    }

    pub(super) fn entry(key: &str) -> Result<Box<dyn Entry>, AppError> {
        Ok(Box::new(KeyringEntry::new(&super::service()?, key)?))
    }
}

/// 测试构建的凭据库：进程内一张表，按（服务名, 键）存值
#[cfg(test)]
mod fake {
    use std::collections::HashMap;
    use std::sync::{Mutex, MutexGuard, OnceLock};

    use super::Entry;
    use crate::errors::AppError;

    type Table = HashMap<(String, String), String>;

    fn locked() -> MutexGuard<'static, Table> {
        static TABLE: OnceLock<Mutex<Table>> = OnceLock::new();
        TABLE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) struct FakeEntry {
        id: (String, String),
    }

    impl FakeEntry {
        pub(super) fn new(service: &str, key: &str) -> Self {
            Self {
                id: (service.to_string(), key.to_string()),
            }
        }
    }

    impl Entry for FakeEntry {
        fn get(&self) -> Result<Option<String>, AppError> {
            Ok(locked().get(&self.id).cloned())
        }

        fn delete(&self) -> Result<(), AppError> {
            locked().remove(&self.id);
            Ok(())
        }
    }

    /// 直接看表，用来断言条目存在哪个服务名下
    pub(super) fn peek(service: &str, key: &str) -> Option<String> {
        locked()
            .get(&(service.to_string(), key.to_string()))
            .cloned()
    }

    /// 直接写表，用来预置一条旧凭据
    pub(super) fn seed(service: &str, key: &str, value: &str) {
        locked().insert((service.to_string(), key.to_string()), value.to_string());
    }

    pub(super) fn entry(key: &str) -> Result<Box<dyn Entry>, AppError> {
        Ok(Box::new(FakeEntry::new(&super::service()?, key)))
    }
}

#[cfg(test)]
use fake::entry;
#[cfg(not(test))]
use os::entry;

/// 读出旧密钥；无条目时返回 `None`。
pub fn get(key: &str) -> Result<Option<String>, AppError> {
    entry(key)?.get()
}

/// 删除条目；本来就没有时不算错误。
pub fn delete(key: &str) -> Result<(), AppError> {
    entry(key)?.delete()
}

/// 测试里预置一条旧凭据，`service` 是它当年所在实例的服务名
#[cfg(test)]
pub fn seed_legacy(service: &str, key: &str, value: &str) {
    fake::seed(service, key, value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_long_standing_identifier_keeps_the_legacy_service_name() {
        assert_eq!(service_name(LEGACY_IDENTIFIER), "only-mini-tool");
    }

    #[test]
    fn other_identifiers_get_their_own_service_name() {
        assert_eq!(
            service_name("com.onlyminitool.app.debug"),
            "only-mini-tool/com.onlyminitool.app.debug"
        );
        assert_eq!(
            service_name("com.example.app"),
            "only-mini-tool/com.example.app"
        );
    }

    #[test]
    fn get_and_delete_go_through_the_service_name_of_this_identifier() {
        init("test");

        seed_legacy("only-mini-tool/test", "api_key", "v");
        assert_eq!(get("api_key").unwrap().as_deref(), Some("v"));
        assert_eq!(
            fake::peek("only-mini-tool/test", "api_key").as_deref(),
            Some("v")
        );
        assert_eq!(fake::peek(LEGACY_SERVICE, "api_key"), None);

        delete("api_key").unwrap();
        assert_eq!(get("api_key").unwrap(), None);
    }

    #[test]
    fn deleting_a_missing_entry_is_not_an_error() {
        init("test");

        delete("never-stored").unwrap();
        assert_eq!(get("never-stored").unwrap(), None);
    }
}
