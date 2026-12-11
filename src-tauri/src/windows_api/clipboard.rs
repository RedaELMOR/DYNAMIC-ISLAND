use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};

use crate::core::events::{ActivityBanner, AppEvent};
use crate::core::state::AppState;

static SUPPRESS_NEXT_SEQ: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardEntry {
    pub id: String,
    pub text: String,
    pub preview: String,
    pub timestamp_ms: u64,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(windows)]
pub fn read_clipboard_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;

    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let result = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let hglobal = HGLOBAL(handle.0 as *mut _);
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < 4096 && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hglobal);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

#[cfg(not(windows))]
pub fn read_clipboard_text() -> Option<String> {
    None
}

#[cfg(windows)]
pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    const CF_UNICODETEXT: u32 = 13;

    let wide: Vec<u16> = OsStr::new(text).encode_wide().chain(Some(0)).collect();
    let byte_len = wide.len() * 2;

    unsafe {
        OpenClipboard(None).map_err(|e| format!("OpenClipboard failed: {}", e))?;
        let res = (|| -> Result<(), String> {
            let _ = EmptyClipboard();
            let hmem =
                GlobalAlloc(GMEM_MOVEABLE, byte_len).map_err(|e| format!("GlobalAlloc: {}", e))?;
            let dst = GlobalLock(hmem) as *mut u16;
            if dst.is_null() {
                return Err("GlobalLock returned null".to_string());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
            let _ = GlobalUnlock(hmem);
            SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0))
                .map_err(|e| format!("SetClipboardData: {}", e))?;
            Ok(())
        })();
        let _ = CloseClipboard();
        if res.is_ok() {
            SUPPRESS_NEXT_SEQ.store(GetClipboardSequenceNumber(), Ordering::Relaxed);
        }
        res
    }
}

#[cfg(not(windows))]
pub fn write_clipboard_text(_text: &str) -> Result<(), String> {
    Ok(())
}

pub fn push_clipboard_entry(state: &Arc<AppState>, text: String) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    let preview: String = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(96)
        .collect();

    let entry = ClipboardEntry {
        id: format!("cb-{}", now_ms()),
        text: text.chars().take(2048).collect(),
        preview,
        timestamp_ms: now_ms(),
    };

    let updated = {
        let mut hist = state.clipboard_history.write().unwrap();
        hist.retain(|e| e.text != entry.text);
        hist.insert(0, entry);
        if hist.len() > 10 {
            hist.truncate(10);
        }
        hist.clone()
    };

    state.event_bus.publish(AppEvent::ClipboardUpdated(updated));
}

pub fn start_clipboard_watcher(state: Arc<AppState>) {
    #[cfg(windows)]
    tauri::async_runtime::spawn(async move {
        use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

        let mut last_seq = unsafe { GetClipboardSequenceNumber() };

        loop {
            let (toast_enabled, shelf_enabled, perf_mode) = {
                let s = state.settings.read().unwrap();
                (s.modules.clipboard_toast, s.modules.shelf, s.performance_mode)
            };

            let seq = unsafe { GetClipboardSequenceNumber() };
            if seq != last_seq && last_seq != 0 {
                last_seq = seq;
                let suppressed = SUPPRESS_NEXT_SEQ.load(Ordering::Relaxed);
                if seq != suppressed {
                    let clip_text = if shelf_enabled {
                        read_clipboard_text()
                    } else {
                        None
                    };

                    if let Some(ref txt) = clip_text {
                        push_clipboard_entry(&state, txt.clone());
                    }

                    if toast_enabled {
                        let subtitle = clip_text
                            .as_deref()
                            .map(|t| {
                                let clean: String = t
                                    .lines()
                                    .next()
                                    .unwrap_or("")
                                    .trim()
                                    .chars()
                                    .take(42)
                                    .collect();
                                if clean.is_empty() {
                                    "Ready to paste".to_string()
                                } else {
                                    clean
                                }
                            })
                            .unwrap_or_else(|| "Ready to paste".to_string());

                        state.event_bus.publish(AppEvent::ActivityTriggered(ActivityBanner {
                            id: format!("clip-{}", seq),
                            kind: "clipboard".to_string(),
                            title: "Copied to Clipboard".to_string(),
                            subtitle,
                            accent: Some("#61DFFF".to_string()),
                            duration_ms: 2300,
                            action_path: None,
                        }));
                    }
                }
            } else {
                last_seq = seq;
            }

            let sleep_ms = if perf_mode { 1100 } else { 500 };
            tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
        }
    });

    #[cfg(not(windows))]
    let _ = state;
}
