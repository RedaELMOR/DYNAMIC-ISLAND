use std::sync::Arc;
use std::time::Duration;
use serde::{Deserialize, Serialize};

use crate::core::events::AppEvent;
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySnapshot {
    pub mic_active: bool,
    pub mic_apps: Vec<String>,
    pub cam_active: bool,
    pub cam_apps: Vec<String>,
}

#[cfg(windows)]
fn scan_consent_store(device: &str) -> Vec<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ, REG_QWORD, REG_VALUE_TYPE,
    };

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn clean_app_label(raw: &str) -> String {
        let normalized = raw.replace('#', "\\");
        let base = normalized
            .rsplit('\\')
            .next()
            .unwrap_or(&normalized)
            .split('_')
            .next()
            .unwrap_or(&normalized)
            .trim_end_matches(".exe")
            .trim_end_matches(".EXE");
        if base.is_empty() {
            "App".to_string()
        } else {
            base.to_string()
        }
    }

    fn read_qword(hkey: HKEY, name: &str) -> Option<u64> {
        let val_name = wide(name);
        let mut kind = REG_VALUE_TYPE::default();
        let mut buf = [0u8; 8];
        let mut len = 8u32;
        unsafe {
            if RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr()),
                Some(&mut len),
            )
            .is_ok()
                && kind == REG_QWORD
                && len == 8
            {
                Some(u64::from_le_bytes(buf))
            } else {
                None
            }
        }
    }

    fn scan_key(path: &str, out: &mut Vec<String>, recurse_non_packaged: bool) {
        let wpath = wide(path);
        unsafe {
            let mut root = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wpath.as_ptr()),
                0,
                KEY_READ,
                &mut root,
            )
            .is_err()
            {
                return;
            }

            let mut idx = 0u32;
            loop {
                let mut name_buf = [0u16; 260];
                let mut name_len = name_buf.len() as u32;
                let status = RegEnumKeyExW(
                    root,
                    idx,
                    windows::core::PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    windows::core::PWSTR::null(),
                    None,
                    None,
                );
                if status.is_err() {
                    break;
                }
                idx += 1;

                let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                if sub_name.eq_ignore_ascii_case("NonPackaged") {
                    if recurse_non_packaged {
                        scan_key(&format!("{}\\{}", path, sub_name), out, false);
                    }
                    continue;
                }

                let sub_path = wide(&format!("{}\\{}", path, sub_name));
                let mut sub_key = HKEY::default();
                if RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(sub_path.as_ptr()),
                    0,
                    KEY_READ,
                    &mut sub_key,
                )
                .is_ok()
                {
                    let start = read_qword(sub_key, "LastUsedTimeStart").unwrap_or(0);
                    let stop = read_qword(sub_key, "LastUsedTimeStop").unwrap_or(1);
                    if start > 0 && stop == 0 {
                        let label = clean_app_label(&sub_name);
                        if !out.contains(&label) {
                            out.push(label);
                        }
                    }
                    let _ = RegCloseKey(sub_key);
                }
            }

            let _ = RegCloseKey(root);
        }
    }

    let mut active = Vec::new();
    let base = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{}",
        device
    );
    scan_key(&base, &mut active, true);
    active
}

pub fn start_privacy_watcher(state: Arc<AppState>) {
    #[cfg(windows)]
    tauri::async_runtime::spawn(async move {
        let mut last = PrivacySnapshot::default();
        loop {
            let (enabled, perf) = {
                let s = state.settings.read().unwrap();
                (s.modules.privacy_dots, s.performance_mode)
            };

            let next = if enabled {
                let mic_apps = scan_consent_store("microphone");
                let cam_apps = scan_consent_store("webcam");
                PrivacySnapshot {
                    mic_active: !mic_apps.is_empty(),
                    mic_apps,
                    cam_active: !cam_apps.is_empty(),
                    cam_apps,
                }
            } else {
                PrivacySnapshot::default()
            };

            if next != last {
                last = next.clone();
                *state.privacy.write().unwrap() = next.clone();
                state.event_bus.publish(AppEvent::PrivacyUpdated(next));
            }

            let sleep_ms = if perf { 2400 } else { 1200 };
            tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
        }
    });

    #[cfg(not(windows))]
    let _ = state;
}
