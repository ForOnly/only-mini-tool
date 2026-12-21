//! 屏幕取图：GDI 从各显示器的 DC 拷像素。进程按显示器 DPI 感知，拷到的就是该显示器的物理像素，
//! 与 `availableMonitors()` 报的位置同一个坐标系。光标不在位图里；独占全屏的应用（多数游戏）取不到画面。

use crate::domain::ScreenRegion;
use crate::errors::AppError;

/// 一块显示器此刻的画面。`origin` 是它在虚拟屏幕上的物理像素位置。
#[derive(Debug, Clone)]
pub struct MonitorImage {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
    /// 自上而下的 RGBA 行
    pub rgba: Vec<u8>,
}

fn capture_error(what: &str) -> AppError {
    AppError::coded("app.screen_capture_failed", what)
}

impl MonitorImage {
    /// 选区落在本显示器内的那一块；完全在显示器之外时为空。
    pub fn crop(&self, region: ScreenRegion) -> Option<image::RgbaImage> {
        let (left, top) = (region.x - self.origin_x, region.y - self.origin_y);
        // 选区整个在显示器的右边或下边
        if left >= self.width as i32 || top >= self.height as i32 {
            return None;
        }
        let (left, top) = (left.max(0), top.max(0));
        let right = (region.x.saturating_add(region.width as i32) - self.origin_x)
            .clamp(left, self.width as i32);
        let bottom = (region.y.saturating_add(region.height as i32) - self.origin_y)
            .clamp(top, self.height as i32);
        let (width, height) = ((right - left) as u32, (bottom - top) as u32);
        if width == 0 || height == 0 {
            return None;
        }
        let stride = self.width as usize * 4;
        let (start, len) = (left as usize * 4, width as usize * 4);
        let mut out = Vec::with_capacity(len * height as usize);
        for row in top as usize..bottom as usize {
            out.extend_from_slice(&self.rgba[row * stride + start..row * stride + start + len]);
        }
        image::RgbaImage::from_raw(width, height, out)
    }
}

pub fn capture_monitors() -> Result<Vec<MonitorImage>, AppError> {
    platform::capture_monitors()
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{RECT, TRUE};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDCW, DeleteDC, DeleteObject,
        EnumDisplayMonitors, GetDIBits, GetMonitorInfoW, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFOEXW, SRCCOPY,
    };

    use super::{capture_error, AppError, MonitorImage};

    struct Monitor {
        left: i32,
        top: i32,
        width: u32,
        height: u32,
        device: Vec<u16>,
    }

    unsafe extern "system" fn collect_monitor(
        monitor: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        data: isize,
    ) -> i32 {
        let monitors = &mut *(data as *mut Vec<Monitor>);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo) != 0 {
            let rect = info.monitorInfo.rcMonitor;
            monitors.push(Monitor {
                left: rect.left,
                top: rect.top,
                width: rect.right.saturating_sub(rect.left).max(0) as u32,
                height: rect.bottom.saturating_sub(rect.top).max(0) as u32,
                device: info
                    .szDevice
                    .iter()
                    .copied()
                    .take_while(|&c| c != 0)
                    .collect(),
            });
        }
        TRUE
    }

    /// 已经建出来的 GDI 句柄，出错与用完都从这里关掉。
    struct Handles {
        screen: *mut c_void,
        memory: *mut c_void,
        bitmap: *mut c_void,
    }

    impl Handles {
        unsafe fn release(self) {
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.memory.is_null() {
                DeleteDC(self.memory);
            }
            if !self.screen.is_null() {
                DeleteDC(self.screen);
            }
        }
    }

    fn capture(monitor: &Monitor) -> Result<MonitorImage, AppError> {
        if monitor.width == 0 || monitor.height == 0 {
            return Err(capture_error("monitor has no pixels"));
        }
        let mut device = monitor.device.clone();
        device.push(0);
        let (width, height) = (monitor.width as i32, monitor.height as i32);

        // SAFETY: 句柄用完即由 Handles 释放；位图在读像素之前已经选回原来的对象，这是 GetDIBits 的要求
        unsafe {
            let screen = CreateDCW(
                std::ptr::null(),
                device.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
            );
            if screen.is_null() {
                return Err(capture_error("CreateDC failed"));
            }
            let memory = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let handles = Handles {
                screen,
                memory,
                bitmap,
            };
            if memory.is_null() || bitmap.is_null() {
                handles.release();
                return Err(capture_error("CreateCompatibleBitmap failed"));
            }

            let previous = SelectObject(memory, bitmap);
            let copied = BitBlt(memory, 0, 0, width, height, screen, 0, 0, SRCCOPY) != 0;
            SelectObject(memory, previous);

            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            // 负数 = 行自上而下，省一次翻转
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut pixels = vec![0u8; monitor.width as usize * monitor.height as usize * 4];
            let lines = GetDIBits(
                memory,
                bitmap,
                0,
                monitor.height,
                pixels.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            handles.release();
            if !copied || lines != height {
                return Err(capture_error("BitBlt / GetDIBits failed"));
            }

            // BGRA → RGBA；BitBlt 不写透明度，统一置成不透明
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
                pixel[3] = 255;
            }
            Ok(MonitorImage {
                origin_x: monitor.left,
                origin_y: monitor.top,
                width: monitor.width,
                height: monitor.height,
                rgba: pixels,
            })
        }
    }

    pub fn capture_monitors() -> Result<Vec<MonitorImage>, AppError> {
        let mut monitors: Vec<Monitor> = Vec::new();
        // SAFETY: 回调只往 data 指向的 Vec 里推，枚举期间没有别的读写
        let listed = unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(collect_monitor),
                &mut monitors as *mut Vec<Monitor> as isize,
            )
        };
        if listed == 0 {
            return Err(capture_error("EnumDisplayMonitors failed"));
        }
        monitors.iter().map(capture).collect()
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{capture_error, AppError, MonitorImage};

    pub fn capture_monitors() -> Result<Vec<MonitorImage>, AppError> {
        Err(capture_error(
            "screen capture is only implemented on Windows",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4×3 的图，每个像素一个序号
    fn image(origin_x: i32, origin_y: i32) -> MonitorImage {
        let rgba: Vec<u8> = (0..4 * 3).flat_map(|n| [n, n, n, 255]).collect();
        MonitorImage {
            origin_x,
            origin_y,
            width: 4,
            height: 3,
            rgba,
        }
    }

    fn region(x: i32, y: i32, width: u32, height: u32) -> ScreenRegion {
        ScreenRegion {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn crop_returns_the_pixels_inside_the_monitor() {
        // 副屏在主屏左边：原点是负的
        let crop = image(-1920, 100)
            .crop(region(-1918, 101, 2, 2))
            .expect("inside");
        assert_eq!(crop.dimensions(), (2, 2));
        // 第二行第三列起
        assert_eq!(crop.get_pixel(0, 0).0, [6, 6, 6, 255]);
        assert_eq!(crop.get_pixel(1, 1).0, [11, 11, 11, 255]);
    }

    #[test]
    fn crop_keeps_only_the_part_inside_and_drops_a_selection_outside() {
        // 选区左上角超出显示器：裁到显示器边缘
        let crop = image(0, 0)
            .crop(region(-2, -1, 4, 3))
            .expect("partly inside");
        assert_eq!(crop.dimensions(), (2, 2));
        assert_eq!(crop.get_pixel(0, 0).0, [0, 0, 0, 255]);
        // 整个选区都在显示器外面
        assert!(image(0, 0).crop(region(10, 10, 3, 3)).is_none());
        // 宽或高为 0
        assert!(image(0, 0).crop(region(1, 1, 0, 3)).is_none());
    }
}
