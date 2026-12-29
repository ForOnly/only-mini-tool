//! OCR 引擎密钥的存量迁移：旧版本把密码字段存在 OS 凭据库里，现在和其他字段一样
//! 存在 settings 表。启动时把凭据库里的密钥搬进数据库，之后运行时只认数据库。

use crate::domain::{engine_setting_key, OcrFieldKind, SETTING_OCR_SECRETS_MIGRATED};
use crate::errors::AppError;
use crate::infrastructure::database::Database;
use crate::infrastructure::secret_store;
use crate::services::settings_service::SettingsService;

use super::engines::baidu;
use super::registry::OcrRegistry;

/// 把凭据库里的存量密钥迁进数据库，再清掉凭据库里的条目；数据库里已有值的不覆盖。
/// 必须在 `SettingsService::ensure_defaults` 之后跑：schema 重置后的库是空的，
/// 凭据库要先被那边清过，旧密钥才不会被当成存量搬回来。
/// 成功跑完一次记下标记，之后启动直接跳过；重置会删掉标记，重新清一遍再迁。
pub fn migrate_legacy_secrets(db: &Database) -> Result<(), AppError> {
    if SettingsService::get(db, SETTING_OCR_SECRETS_MIGRATED)?.is_some() {
        return Ok(());
    }
    let registry = OcrRegistry::global();
    for spec in registry.specs() {
        for field in spec.fields {
            if field.kind != OcrFieldKind::Password {
                continue;
            }
            let key = engine_setting_key(spec.id, field.name);
            let Some(legacy) = secret_store::get(&key)? else {
                continue;
            };
            if SettingsService::get(db, &key)?
                .unwrap_or_default()
                .is_empty()
            {
                SettingsService::set_raw(db, &key, &legacy)?;
            }
            secret_store::delete(&key)?;
        }
    }
    SettingsService::set_raw(db, SETTING_OCR_SECRETS_MIGRATED, "true")
}

/// schema wipe 时清掉凭据库里残留的旧密钥，并失效百度 token 缓存。
pub fn wipe_engine_secrets_on_schema_reset() -> Result<(), AppError> {
    let registry = OcrRegistry::global();
    for spec in registry.specs() {
        for field in spec.fields {
            if field.kind == OcrFieldKind::Password {
                let key = engine_setting_key(spec.id, field.name);
                secret_store::delete(&key)?;
            }
        }
    }
    baidu::invalidate_token_cache();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{init_secret_store, TempDir};

    /// 凭据库在测试构建里是进程内共享的一张表，并行用例各用各的字段
    fn db() -> (TempDir, Database) {
        let dir = TempDir::new("ocr-secrets");
        let db = Database::in_memory(dir.path()).expect("in-memory db");
        init_secret_store();
        (dir, db)
    }

    #[test]
    fn legacy_secret_moves_into_the_database_and_leaves_the_credential_store() {
        let (_dir, db) = db();
        let key = engine_setting_key("baidu", "api_key");
        secret_store::seed_legacy("only-mini-tool/test", &key, "legacy-key");

        migrate_legacy_secrets(&db).expect("migrate");
        assert_eq!(
            SettingsService::get(&db, &key).unwrap().as_deref(),
            Some("legacy-key")
        );
        assert_eq!(secret_store::get(&key).unwrap(), None);

        // 迁完记下标记，之后再跑连凭据库都不读，更不会动库里的值
        SettingsService::set_raw(&db, &key, "rotated-key").unwrap();
        migrate_legacy_secrets(&db).expect("migrate again");
        assert_eq!(
            SettingsService::get(&db, &key).unwrap().as_deref(),
            Some("rotated-key")
        );
    }

    #[test]
    fn a_secret_already_in_the_database_wins_and_the_leftover_is_dropped() {
        let (_dir, db) = db();
        let key = engine_setting_key("baidu", "secret_key");
        SettingsService::set_raw(&db, &key, "current-key").unwrap();
        secret_store::seed_legacy("only-mini-tool/test", &key, "stale-key");

        migrate_legacy_secrets(&db).expect("migrate");
        assert_eq!(
            SettingsService::get(&db, &key).unwrap().as_deref(),
            Some("current-key")
        );
        assert_eq!(secret_store::get(&key).unwrap(), None);
    }

    #[test]
    fn the_migration_marker_skips_later_runs() {
        let (_dir, db) = db();
        let key = engine_setting_key("paddle", "access_token");
        secret_store::seed_legacy("only-mini-tool/test", &key, "legacy-key");

        migrate_legacy_secrets(&db).expect("migrate");
        assert_eq!(
            SettingsService::get(&db, SETTING_OCR_SECRETS_MIGRATED)
                .unwrap()
                .as_deref(),
            Some("true")
        );

        // 有标记后不再读凭据库：新塞进来的旧密钥不会盖掉库里的值。
        // 只看库这边：并行的用例建新库时会清一遍共享的凭据库，凭据库里还剩什么不由这里说了算
        secret_store::seed_legacy("only-mini-tool/test", &key, "another-legacy");
        migrate_legacy_secrets(&db).expect("migrate again");
        assert_eq!(
            SettingsService::get(&db, &key).unwrap().as_deref(),
            Some("legacy-key")
        );
    }
}
