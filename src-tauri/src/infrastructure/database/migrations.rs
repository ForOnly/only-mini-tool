use rusqlite::{Connection, OptionalExtension};

use crate::errors::AppError;

struct Migration {
    version: i32,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../../../migrations/001_settings.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("../../../migrations/002_settings_pk_audit.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("../../../migrations/003_scripts.sql"),
    },
    Migration {
        version: 4,
        sql: include_str!("../../../migrations/004_script_venv.sql"),
    },
];

fn current_version(conn: &Connection) -> Result<i32, AppError> {
    let exists: bool = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_version'",
            [],
            |_| Ok(()),
        )
        .optional()
        .map_err(|error| AppError::DbError {
            message: error.to_string(),
        })?
        .is_some();

    if !exists {
        return Ok(0);
    }

    conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )
    .map_err(|error| AppError::DbError {
        message: error.to_string(),
    })
}

pub fn run_migrations(conn: &Connection) -> Result<(), AppError> {
    apply_migrations(conn, MIGRATIONS)
}

fn apply_migrations(conn: &Connection, migrations: &[Migration]) -> Result<(), AppError> {
    let mut version = current_version(conn)?;
    for migration in migrations {
        if migration.version <= version {
            continue;
        }
        // SQL 与版本登记同一事务：中途失败整体回滚，不会留下改了一半的表结构
        let tx = conn
            .unchecked_transaction()
            .map_err(|error| AppError::DbError {
                message: format!("migration {} failed to begin: {error}", migration.version),
            })?;
        tx.execute_batch(migration.sql)
            .map_err(|error| AppError::DbError {
                message: format!("migration {} failed: {error}", migration.version),
            })?;
        tx.execute(
            "INSERT OR IGNORE INTO schema_version (version, applied_at) VALUES (?1, datetime('now'))",
            [migration.version],
        )
        .map_err(|error| AppError::DbError {
            message: format!("record migration {}: {error}", migration.version),
        })?;
        tx.commit().map_err(|error| AppError::DbError {
            message: format!("commit migration {}: {error}", migration.version),
        })?;
        version = migration.version;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &str = "CREATE TABLE schema_version (version INTEGER PRIMARY KEY, \
        applied_at TEXT NOT NULL DEFAULT (datetime('now'))); \
        CREATE TABLE t (id INTEGER PRIMARY KEY);";
    const V2_BROKEN: &str =
        "CREATE TABLE half (id INTEGER PRIMARY KEY); INSERT INTO no_such_table VALUES (1);";
    const V2_FIXED: &str = "CREATE TABLE half (id INTEGER PRIMARY KEY);";

    fn table_exists(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1",
            [name],
            |_| Ok(()),
        )
        .optional()
        .expect("query sqlite_master")
        .is_some()
    }

    #[test]
    fn failed_migration_rolls_back_and_can_resume() {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        let broken = [
            Migration {
                version: 1,
                sql: V1,
            },
            Migration {
                version: 2,
                sql: V2_BROKEN,
            },
        ];
        assert!(
            apply_migrations(&conn, &broken).is_err(),
            "broken migration must fail"
        );

        assert_eq!(current_version(&conn).expect("version"), 1);
        assert!(
            !table_exists(&conn, "half"),
            "statements before the failure must be rolled back"
        );

        let fixed = [
            Migration {
                version: 1,
                sql: V1,
            },
            Migration {
                version: 2,
                sql: V2_FIXED,
            },
        ];
        apply_migrations(&conn, &fixed).expect("resume after failure");
        assert_eq!(current_version(&conn).expect("version"), 2);
        assert!(table_exists(&conn, "half"));
    }
}
