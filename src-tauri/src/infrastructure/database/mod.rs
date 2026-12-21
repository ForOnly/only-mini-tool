pub(crate) mod migrations;

use std::sync::Mutex;

use rusqlite::Connection;
use tauri::AppHandle;

use crate::errors::AppError;
use crate::infrastructure::filesystem;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn new(app: &AppHandle) -> Result<Self, AppError> {
        filesystem::ensure_dirs(app)?;
        let data_dir = filesystem::app_data_dir(app)?;
        let db_path = data_dir.join("data.db");
        let conn = Connection::open(db_path).map_err(|error| AppError::DbError {
            message: error.to_string(),
        })?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(|error| AppError::DbError {
                message: error.to_string(),
            })?;
        migrations::run_migrations(&conn, &data_dir)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// 测试用：内存库，走同一套迁移与外键约束。
    #[cfg(test)]
    pub fn in_memory(data_dir: &std::path::Path) -> Result<Self, AppError> {
        let conn = Connection::open_in_memory().map_err(|error| AppError::DbError {
            message: error.to_string(),
        })?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")
            .map_err(|error| AppError::DbError {
                message: error.to_string(),
            })?;
        migrations::run_migrations(&conn, data_dir)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn with_conn<T, F>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&Connection) -> Result<T, AppError>,
    {
        let conn = self.conn.lock().map_err(|_| AppError::InternalError {
            message: "database lock poisoned".into(),
        })?;
        f(&conn)
    }

    /// 在一个事务里执行；`f` 拿到的是事务连接，多步写入要么全成要么全不成。
    pub fn with_tx<T, F>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&Connection) -> Result<T, AppError>,
    {
        let conn = self.conn.lock().map_err(|_| AppError::InternalError {
            message: "database lock poisoned".into(),
        })?;
        let tx = conn
            .unchecked_transaction()
            .map_err(|error| AppError::DbError {
                message: format!("transaction begin failed: {error}"),
            })?;
        match f(&tx) {
            Ok(value) => {
                tx.commit().map_err(|error| AppError::DbError {
                    message: format!("transaction commit failed: {error}"),
                })?;
                Ok(value)
            }
            Err(error) => {
                let _ = tx.rollback();
                Err(error)
            }
        }
    }
}
