use std::sync::Arc;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use tauri::{Emitter, PhysicalPosition, PhysicalSize, WebviewWindow};
use tracing::{debug, warn};

use crate::core::config::AppSettings;
use crate::core::state::AppState;

pub const OVERLAY_LOGICAL_WIDTH: f64 = 620.0;
pub const OVERLAY_LOGICAL_HEIGHT: f64 = 420.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfoDto {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub work_top: i32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::mem::size_of;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    };
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowLongPtrW, GetWindowRect, SetForegroundWindow, SetWindowLongPtrW,
        SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, MONITORINFOF_PRIMARY, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    struct EnumData {
        monitors: Vec<MonitorInfoDto>,
    }

    unsafe extern "system" fn enum_monitors_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let data = &mut *(lparam.0 as *mut EnumData);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut _ as *mut _).as_bool() {
            let mut dpi_x: u32 = 96;
            let mut dpi_y: u32 = 96;
            let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            let scale_factor = (dpi_x as f64) / 96.0;

            let rc = info.monitorInfo.rcMonitor;
            let rc_work = info.monitorInfo.rcWork;
            let raw_name = &info.szDevice;
            let len = raw_name.iter().position(|&c| c == 0).unwrap_or(raw_name.len());
            let name = String::from_utf16_lossy(&raw_name[..len]);
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

            data.monitors.push(MonitorInfoDto {
                index: data.monitors.len(),
                name: if is_primary {
                    format!("Primary Display ({})", name.trim_start_matches("\\\\.\\"))
                } else {
                    format!(
                        "Display {} ({})",
                        data.monitors.len() + 1,
                        name.trim_start_matches("\\\\.\\")
                    )
                },
                width: (rc.right - rc.left).max(1) as u32,
                height: (rc.bottom - rc.top).max(1) as u32,
                x: rc.left,
                y: rc.top,
                work_top: rc_work.top,
                scale_factor: if scale_factor > 0.25 { scale_factor } else { 1.0 },
                is_primary,
            });
        }
        BOOL(1)
    }

    pub fn enumerate_monitors() -> Vec<MonitorInfoDto> {
        let mut data = EnumData {
            monitors: Vec::new(),
        };
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(enum_monitors_proc),
                LPARAM(&mut data as *mut EnumData as isize),
            );
        }
        data.monitors.sort_by_key(|m| !m.is_primary);
        for (i, m) in data.monitors.iter_mut().enumerate() {
            m.index = i;
        }
        data.monitors
    }

    // Single atomic GWL_EXSTYLE update avoids main-thread vs background-thread races
    // that could otherwise drop WS_EX_TRANSPARENT and block clicks on windows underneath.
    pub fn set_overlay_ex_style(hwnd_raw: isize, click_through: bool, allow_keyboard: bool) {
        let hwnd = HWND(hwnd_raw as *mut _);
        unsafe {
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let mut updated = (ex_style
                | (WS_EX_TOOLWINDOW.0 as isize)
                | (WS_EX_TOPMOST.0 as isize)
                | (WS_EX_LAYERED.0 as isize))
                & !(WS_EX_APPWINDOW.0 as isize);

            if click_through {
                updated |= WS_EX_TRANSPARENT.0 as isize;
            } else {
                updated &= !(WS_EX_TRANSPARENT.0 as isize);
            }

            if allow_keyboard && !click_through {
                updated &= !(WS_EX_NOACTIVATE.0 as isize);
            } else {
                updated |= WS_EX_NOACTIVATE.0 as isize;
            }

            if updated != ex_style {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, updated);
            }
        }
    }

    pub fn focus_for_keyboard(hwnd_raw: isize) {
        set_overlay_ex_style(hwnd_raw, false, true);
        let hwnd = HWND(hwnd_raw as *mut _);
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn configure_hwnd(hwnd_raw: isize) {
        let hwnd = HWND(hwnd_raw as *mut _);
        set_overlay_ex_style(hwnd_raw, true, false);
        unsafe {
            let corner_pref = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const _,
                size_of::<u32>() as u32,
            );
            let border_none: u32 = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_none as *const _ as *const _,
                size_of::<u32>() as u32,
            );

            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    pub fn reinforce_topmost(hwnd_raw: isize) {
        let hwnd = HWND(hwnd_raw as *mut _);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn get_cursor_pos() -> Option<(i32, i32)> {
        let mut pt = POINT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok() {
                Some((pt.x, pt.y))
            } else {
                None
            }
        }
    }

    pub fn is_left_button_down() -> bool {
        unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
    }

    pub fn get_client_origin_and_rect(hwnd_raw: isize) -> Option<((i32, i32), (i32, i32, i32, i32))> {
        let hwnd = HWND(hwnd_raw as *mut _);
        let mut rect = RECT::default();
        let mut origin = POINT { x: 0, y: 0 };
        unsafe {
            if GetWindowRect(hwnd, &mut rect).is_ok() && ClientToScreen(hwnd, &mut origin).as_bool() {
                Some(((origin.x, origin.y), (rect.left, rect.top, rect.right, rect.bottom)))
            } else {
                None
            }
        }
    }
}

pub fn list_monitors() -> Vec<MonitorInfoDto> {
    #[cfg(windows)]
    {
        win::enumerate_monitors()
    }
    #[cfg(not(windows))]
    {
        vec![MonitorInfoDto {
            index: 0,
            name: "Primary Display".to_string(),
            width: 1920,
            height: 1080,
            x: 0,
            y: 0,
            work_top: 0,
            scale_factor: 1.0,
            is_primary: true,
        }]
    }
}

pub fn configure_overlay_window(window: &WebviewWindow) {
    let _ = window.set_always_on_top(true);
    let _ = window.set_skip_taskbar(true);
    #[cfg(windows)]
    {
        if let Ok(hwnd) = window.hwnd() {
            win::configure_hwnd(hwnd.0 as isize);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window.set_ignore_cursor_events(true);
    }
}

pub fn position_overlay_window(window: &WebviewWindow, settings: &AppSettings) {
    let monitors = list_monitors();
    if monitors.is_empty() {
        return;
    }
    let monitor = monitors
        .get(settings.monitor_index)
        .or_else(|| monitors.first())
        .unwrap();

    let scale = monitor.scale_factor;
    let phys_w = (OVERLAY_LOGICAL_WIDTH * scale).round() as u32;
    let phys_h = (OVERLAY_LOGICAL_HEIGHT * scale).round() as u32;

    let offset_x = (settings.horizontal_offset as f64 * scale).round() as i32;
    let center_x = monitor.x + ((monitor.width as i32 - phys_w as i32) / 2) + offset_x;
    let clamped_x = center_x.clamp(
        monitor.x - (phys_w as i32 / 3),
        monitor.x + monitor.width as i32 - (phys_w as i32 * 2 / 3),
    );

    let anchor_top = monitor.work_top.max(monitor.y);

    if let Err(err) = window.set_size(PhysicalSize::new(phys_w, phys_h)) {
        warn!("failed to set overlay size: {}", err);
    }
    if let Err(err) = window.set_position(PhysicalPosition::new(clamped_x, anchor_top)) {
        warn!("failed to set overlay position: {}", err);
    }

    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        win::reinforce_topmost(hwnd.0 as isize);
    }

    debug!(
        "positioned overlay on monitor {} ({}x{} @ {:.2}x) -> ({}, {})",
        monitor.index, monitor.width, monitor.height, scale, clamped_x, anchor_top
    );
}

pub fn set_keyboard_input_enabled(window: &WebviewWindow, allow: bool) {
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        let raw = hwnd.0 as isize;
        if allow {
            win::focus_for_keyboard(raw);
        } else {
            win::set_overlay_ex_style(raw, false, false);
        }
    }
    #[cfg(not(windows))]
    let _ = (window, allow);
}

pub fn start_hit_test_loop(window: WebviewWindow, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let mut currently_ignoring = true;
        let mut ticks: u32 = 0;

        #[cfg(windows)]
        let hwnd_raw = window.hwnd().ok().map(|h| h.0 as isize);

        loop {
            let is_visible = *state.island_visible.read().unwrap();
            let is_fullscreen_hidden = {
                let fs = *state.is_fullscreen.read().unwrap();
                let hide = state.settings.read().unwrap().hide_in_fullscreen;
                fs && hide
            };

            if !is_visible || is_fullscreen_hidden {
                if !currently_ignoring {
                    #[cfg(windows)]
                    if let Some(hwnd) = hwnd_raw {
                        win::set_overlay_ex_style(hwnd, true, false);
                    }
                    currently_ignoring = true;
                }
                tokio::time::sleep(Duration::from_millis(120)).await;
                continue;
            }

            #[cfg(windows)]
            {
                // Auto-clear stale drag state if the mouse button is no longer physically held down
                let mut is_dragging = *state.is_dragging.read().unwrap();
                if is_dragging && !win::is_left_button_down() {
                    *state.is_dragging.write().unwrap() = false;
                    is_dragging = false;
                }

                if is_dragging {
                    if currently_ignoring {
                        if let Some(hwnd) = hwnd_raw {
                            win::set_overlay_ex_style(hwnd, false, false);
                        }
                        currently_ignoring = false;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    continue;
                }

                if let (Some(hwnd), Some((cx, cy))) = (hwnd_raw, win::get_cursor_pos()) {
                    if let Some(((ox, oy), (wl, wt, wr, wb))) = win::get_client_origin_and_rect(hwnd) {
                        let scale = window.scale_factor().unwrap_or(1.0);
                        let rect = *state.capsule_rect.read().unwrap();
                        let pad = (2.0 * scale).round() as i32;

                        let left = ox + (rect.x * scale).round() as i32 - pad;
                        let top = oy + (rect.y * scale).round() as i32 - pad;
                        let right = ox + ((rect.x + rect.width) * scale).round() as i32 + pad;
                        let bottom = oy + ((rect.y + rect.height) * scale).round() as i32 + pad;

                        let inside = cx >= left && cx <= right && cy >= top && cy <= bottom;
                        let should_ignore = !inside;

                        // Leaving the capsule immediately drops keyboard capture so background apps click cleanly
                        let mut allow_kb = *state.allow_keyboard.read().unwrap();
                        if should_ignore && allow_kb {
                            *state.allow_keyboard.write().unwrap() = false;
                            allow_kb = false;
                        }

                        if should_ignore != currently_ignoring {
                            win::set_overlay_ex_style(hwnd, should_ignore, allow_kb);
                            currently_ignoring = should_ignore;
                            if should_ignore {
                                let _ = window.emit("island://cursor-outside", ());
                            }
                        }

                        ticks = ticks.wrapping_add(1);
                        if ticks % 120 == 0 {
                            win::set_overlay_ex_style(hwnd, currently_ignoring, allow_kb);
                            win::reinforce_topmost(hwnd);
                        }

                        let near_overlay = cx >= wl - 48 && cx <= wr + 48 && cy >= wt - 16 && cy <= wb + 48;
                        let sleep_ms = if near_overlay { 16 } else { 75 };
                        tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
                        continue;
                    }
                }
            }

            tokio::time::sleep(Duration::from_millis(60)).await;
        }
    });
}
