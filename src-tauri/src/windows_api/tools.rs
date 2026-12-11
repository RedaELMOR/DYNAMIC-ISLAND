use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};

use crate::core::events::{ActivityBanner, AppEvent};
use crate::core::state::AppState;
use crate::windows_api::clipboard::write_clipboard_text;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShelfFile {
    pub id: String,
    pub path: String,
    pub name: String,
    pub ext: String,
    pub size_bytes: u64,
    pub is_dir: bool,
    pub added_at_ms: u64,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn add_files_to_shelf(state: &Arc<AppState>, paths: Vec<String>) -> Vec<ShelfFile> {
    let mut shelf = state.shelf_files.write().unwrap();
    let ts = now_ms();

    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() || shelf.iter().any(|f| f.path.eq_ignore_ascii_case(trimmed)) {
            continue;
        }
        let p = Path::new(trimmed);
        let meta = fs::metadata(p).ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| trimmed.to_string());
        let ext = if is_dir {
            "folder".to_string()
        } else {
            p.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };

        let next_idx = shelf.len();
        shelf.insert(
            0,
            ShelfFile {
                id: format!("sf-{}-{}", ts, next_idx),
                path: trimmed.to_string(),
                name,
                ext,
                size_bytes,
                is_dir,
                added_at_ms: ts,
            },
        );
    }

    if shelf.len() > 16 {
        shelf.truncate(16);
    }

    let snapshot = shelf.clone();
    drop(shelf);

    let _ = state.storage.save_shelf_files(&snapshot);
    state.event_bus.publish(AppEvent::ShelfUpdated(snapshot.clone()));
    snapshot
}

pub fn remove_file_from_shelf(state: &Arc<AppState>, id: &str) -> Vec<ShelfFile> {
    let snapshot = {
        let mut shelf = state.shelf_files.write().unwrap();
        shelf.retain(|f| f.id != id);
        shelf.clone()
    };
    let _ = state.storage.save_shelf_files(&snapshot);
    state.event_bus.publish(AppEvent::ShelfUpdated(snapshot.clone()));
    snapshot
}

pub fn clear_shelf(state: &Arc<AppState>) -> Vec<ShelfFile> {
    state.shelf_files.write().unwrap().clear();
    let empty = Vec::new();
    let _ = state.storage.save_shelf_files(&empty);
    state.event_bus.publish(AppEvent::ShelfUpdated(empty.clone()));
    empty
}

pub fn save_notes(state: &Arc<AppState>, text: String) -> Result<(), String> {
    let clamped: String = text.chars().take(8000).collect();
    *state.notes.write().unwrap() = clamped.clone();
    state.storage.save_notes(&clamped)?;
    state.event_bus.publish(AppEvent::NotesUpdated(clamped));
    Ok(())
}

#[cfg(windows)]
pub fn open_with_shell(target: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let file: Vec<u16> = OsStr::new(target).encode_wide().chain(Some(0)).collect();
    unsafe {
        let res = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            Err(format!("Failed to open '{}'", target))
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
pub fn open_with_shell(_target: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn reveal_file_in_explorer(path: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let exe: Vec<u16> = OsStr::new("explorer.exe").encode_wide().chain(Some(0)).collect();
    let args: Vec<u16> = OsStr::new(&format!("/select,\"{}\"", path))
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        let res = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(exe.as_ptr()),
            PCWSTR(args.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            Err(format!("Failed to reveal '{}'", path))
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
pub fn reveal_file_in_explorer(_path: &str) -> Result<(), String> {
    Ok(())
}

pub fn trigger_windows_snip() -> Result<(), String> {
    open_with_shell("ms-screenclip:")
}

pub fn launch_eyedropper_picker(state: Arc<AppState>) {
    #[cfg(windows)]
    std::thread::Builder::new()
        .name("color-picker".to_string())
        .spawn(move || {
            use windows::Win32::Foundation::POINT;
            use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON,
            };
            use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

            // Brief notice so the user knows to click anywhere on screen
            state.event_bus.publish(AppEvent::ActivityTriggered(ActivityBanner {
                id: format!("picker-start-{}", now_ms()),
                kind: "color-picker".to_string(),
                title: "Click Anywhere to Pick Color".to_string(),
                subtitle: "Press Esc to cancel".to_string(),
                accent: Some("#61DFFF".to_string()),
                duration_ms: 6000,
                action_path: None,
            }));

            // Wait until initial button release from clicking the button itself
            for _ in 0..40 {
                let down = unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 };
                if !down {
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            std::thread::sleep(Duration::from_millis(80));

            // Wait up to 12 seconds for the user to click a target pixel
            for _ in 0..750 {
                let esc = unsafe { (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 };
                if esc {
                    return;
                }
                let clicked =
                    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 };
                if clicked {
                    let mut pt = POINT::default();
                    unsafe {
                        if GetCursorPos(&mut pt).is_ok() {
                            let hdc = GetDC(None);
                            let colorref = GetPixel(hdc, pt.x, pt.y);
                            let _ = ReleaseDC(None, hdc);
                            let raw = colorref.0;
                            if raw != 0xFFFF_FFFF {
                                let r = (raw & 0xFF) as u8;
                                let g = ((raw >> 8) & 0xFF) as u8;
                                let b = ((raw >> 16) & 0xFF) as u8;
                                let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
                                let _ = write_clipboard_text(&hex);
                                state.event_bus.publish(AppEvent::ActivityTriggered(
                                    ActivityBanner {
                                        id: format!("color-{}", now_ms()),
                                        kind: "color".to_string(),
                                        title: format!("{} Copied", hex),
                                        subtitle: format!("RGB({}, {}, {})", r, g, b),
                                        accent: Some(hex),
                                        duration_ms: 4200,
                                        action_path: None,
                                    },
                                ));
                            }
                        }
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        })
        .ok();

    #[cfg(not(windows))]
    let _ = state;
}
