use std::sync::Mutex;

use crate::infrastructure::database::Database;

pub struct AppState {
    pub db: Database,
}

/// 启动时把系统里的开机自启项对齐到设置失败了，原因留在这里给设置页显示
#[derive(Default)]
pub struct AutostartState {
    pub startup_error: Mutex<Option<String>>,
}

impl AutostartState {
    pub fn startup_error(&self) -> Option<String> {
        self.startup_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn clear_startup_error(&self) {
        *self.startup_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}
