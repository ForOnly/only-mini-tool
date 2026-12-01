//! 应用事件发射：广播到所有窗口。

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::domain::AppEvent;

pub fn emit<T: Serialize + Clone>(app: &AppHandle, event: AppEvent, payload: T) {
    if let Err(error) = app.emit(event.name(), payload) {
        tracing::warn!("[event] emit {} failed: {error}", event.name());
    }
}
