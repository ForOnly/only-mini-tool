//! 截图识别的取图：进入框选时把各显示器整屏拷进内存定格，框选结束后从定格里裁出选区。
//! 定格让覆盖层的收起与取图之间没有时序问题——画面在进入框选那一刻就定了，覆盖层不会进画面。

use std::sync::{Mutex, OnceLock, PoisonError};

use tauri::AppHandle;

use crate::domain::ScreenRegion;
use crate::errors::AppError;
use crate::infrastructure::screen::{self, MonitorImage};

static FROZEN: OnceLock<Mutex<Option<Vec<MonitorImage>>>> = OnceLock::new();

fn frozen() -> std::sync::MutexGuard<'static, Option<Vec<MonitorImage>>> {
    FROZEN
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// 进入框选：拷下各显示器此刻的画面，替换上一次留下的。返回显示器的块数。
pub fn begin() -> Result<usize, AppError> {
    let monitors = screen::capture_monitors()?;
    let mut slot = frozen();
    *slot = Some(monitors);
    Ok(slot.as_ref().map_or(0, Vec::len))
}

/// 结束框选，放掉定格的画面。
pub fn end() {
    *frozen() = None;
}

/// 从定格里裁出选区，写成 OCR 临时目录里的 PNG——之后与其他输入图走同一条识别路径。
pub fn stage_region(app: &AppHandle, region: ScreenRegion) -> Result<String, AppError> {
    let slot = frozen();
    // 选区左上角所在的显示器；完全在所有显示器之外时只有空结果
    let image = slot
        .as_ref()
        .and_then(|monitors| monitors.iter().find_map(|monitor| monitor.crop(region)))
        .ok_or_else(|| AppError::coded("ocr.screenshot_region_empty", format!("{region:?}")))?;
    drop(slot);
    super::temp::write_rgba_temp_png(app, image)
}
