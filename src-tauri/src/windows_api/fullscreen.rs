use std::sync::Arc;
use std::time::Duration;
use tauri::WebviewWindow;

use crate::core::events::AppEvent;
use crate::core::state::AppState;

#[cfg(windows)]
fn detect_fullscreen_on_overlay_monitor(overlay_hwnd_raw: isize) -> bool {
    use std::mem::size_of;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, IsWindowVisible,
        GWL_STYLE, WS_CAPTION, WS_THICKFRAME,
    };

    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || (fg.0 as isize) == overlay_hwnd_raw || !IsWindowVisible(fg).as_bool() {
            return false;
        }

        let overlay_mon =
            MonitorFromWindow(HWND(overlay_hwnd_raw as *mut _), MONITOR_DEFAULTTONEAREST);
        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if overlay_mon != fg_mon {
            return false;
        }

        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return true;
            }
        }

        let mut class_buf = [0u16; 128];
        let len = GetClassNameW(fg, &mut class_buf) as usize;
        let class_name = String::from_utf16_lossy(&class_buf[..len]);
        if matches!(
            class_name.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }

        // Standard maximized desktop windows (browsers, editors) have both WS_CAPTION and WS_THICKFRAME;
        // real fullscreen videos/games remove the titlebar/caption or borderless-cover the monitor.
        let style = GetWindowLongPtrW(fg, GWL_STYLE) as u32;
        let has_standard_frame =
            (style & WS_CAPTION.0) == WS_CAPTION.0 && (style & WS_THICKFRAME.0) == WS_THICKFRAME.0;
        if has_standard_frame {
            return false;
        }

        let mut fg_rect = RECT::default();
        let got_dwm = DwmGetWindowAttribute(
            fg,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut fg_rect as *mut _ as *mut _,
            size_of::<RECT>() as u32,
        )
        .is_ok();
        if !got_dwm && GetWindowRect(fg, &mut fg_rect).is_err() {
            return false;
        }

        let mut mon_info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(fg_mon, &mut mon_info).as_bool() {
            return false;
        }

        let m = mon_info.rcMonitor;
        fg_rect.left <= m.left
            && fg_rect.top <= m.top
            && fg_rect.right >= m.right
            && fg_rect.bottom >= m.bottom
    }
}

pub fn start_fullscreen_watcher(window: WebviewWindow, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        #[cfg(windows)]
        let hwnd_raw = window.hwnd().ok().map(|h| h.0 as isize).unwrap_or(0);

        let mut last_fs = false;
        loop {
            let (hide_in_fs, perf_mode) = {
                let s = state.settings.read().unwrap();
                (s.hide_in_fullscreen, s.performance_mode)
            };
            let interval_ms = if perf_mode { 1500 } else { 800 };

            #[cfg(windows)]
            let is_fs = if hwnd_raw != 0 {
                detect_fullscreen_on_overlay_monitor(hwnd_raw)
            } else {
                false
            };
            #[cfg(not(windows))]
            let is_fs = false;

            if is_fs != last_fs {
                last_fs = is_fs;
                *state.is_fullscreen.write().unwrap() = is_fs;
                let user_visible = *state.island_visible.read().unwrap();
                if hide_in_fs && user_visible {
                    if is_fs {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                    }
                }
                state.event_bus.publish(AppEvent::FullscreenChanged(is_fs));
            }

            tokio::time::sleep(Duration::from_millis(interval_ms)).await;
        }
    });
}
