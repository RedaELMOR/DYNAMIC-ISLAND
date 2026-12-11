use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use serde::{Deserialize, Serialize};

use crate::core::events::{ActivityBanner, AppEvent};
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothDevice {
    pub id: String,
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothSnapshot {
    pub devices: Vec<BluetoothDevice>,
}

#[cfg(windows)]
fn query_bluetooth_batteries() -> HashMap<String, u8> {
    use windows::core::GUID;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
        SetupDiGetDevicePropertyW, DIGCF_ALLCLASSES, DIGCF_PRESENT, SP_DEVINFO_DATA,
    };
    use windows::Win32::Devices::Properties::{
        DEVPKEY_Device_FriendlyName, DEVPROPKEY, DEVPROPTYPE,
    };

    // DEVPKEY_Bluetooth_Battery = {104EA319-6EE2-4701-BD47-8DDBF425BBE5}, pid 2
    const DEVPKEY_BT_BATTERY: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
        pid: 2,
    };

    let mut map = HashMap::new();
    unsafe {
        let Ok(hdev) = SetupDiGetClassDevsW(None, None, None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
        else {
            return map;
        };

        let mut idx = 0u32;
        loop {
            let mut dev_info = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(hdev, idx, &mut dev_info).is_err() {
                break;
            }
            idx += 1;

            let mut prop_type = DEVPROPTYPE::default();
            let mut bat_buf = [0u8; 4];
            let mut req_size = 0u32;
            let got_bat = SetupDiGetDevicePropertyW(
                hdev,
                &dev_info,
                &DEVPKEY_BT_BATTERY,
                &mut prop_type,
                Some(&mut bat_buf),
                Some(&mut req_size),
                0,
            )
            .is_ok();

            if got_bat && req_size >= 1 {
                let pct = bat_buf[0].min(100);
                let mut name_buf = [0u8; 512];
                let mut name_len = 0u32;
                let mut name_type = DEVPROPTYPE::default();
                if SetupDiGetDevicePropertyW(
                    hdev,
                    &dev_info,
                    &DEVPKEY_Device_FriendlyName,
                    &mut name_type,
                    Some(&mut name_buf),
                    Some(&mut name_len),
                    0,
                )
                .is_ok()
                    && name_len >= 2
                {
                    let u16_slice = std::slice::from_raw_parts(
                        name_buf.as_ptr() as *const u16,
                        (name_len as usize) / 2,
                    );
                    let end = u16_slice.iter().position(|&c| c == 0).unwrap_or(u16_slice.len());
                    let friendly = String::from_utf16_lossy(&u16_slice[..end]).trim().to_string();
                    if !friendly.is_empty() {
                        map.insert(friendly.to_lowercase(), pct);
                    }
                }
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(hdev);
    }
    map
}

#[cfg(windows)]
fn scan_connected_bluetooth() -> Vec<BluetoothDevice> {
    use windows::Win32::Devices::Bluetooth::{
        BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindNextDevice,
        BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
    };
    use windows::Win32::Foundation::BOOL;

    let batteries = query_bluetooth_batteries();
    let mut devices = Vec::new();

    unsafe {
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: BOOL(1),
            fReturnRemembered: BOOL(1),
            fReturnUnknown: BOOL(0),
            fReturnConnected: BOOL(1),
            fIssueInquiry: BOOL(0),
            cTimeoutMultiplier: 0,
            hRadio: Default::default(),
        };

        let mut info = BLUETOOTH_DEVICE_INFO {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            ..Default::default()
        };

        if let Ok(find_handle) = BluetoothFindFirstDevice(&params, &mut info) {
            loop {
                let connected = info.fConnected.as_bool();
                if connected {
                    let end = info
                        .szName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.szName.len());
                    let name = String::from_utf16_lossy(&info.szName[..end])
                        .trim()
                        .to_string();
                    if !name.is_empty() {
                        let lower = name.to_lowercase();
                        let battery = batteries.get(&lower).copied().or_else(|| {
                            batteries
                                .iter()
                                .find(|(k, _)| k.contains(&lower) || lower.contains(k.as_str()))
                                .map(|(_, &v)| v)
                        });
                        let addr = info.Address.Anonymous.ullLong;
                        devices.push(BluetoothDevice {
                            id: format!("bt-{:x}", addr),
                            name,
                            connected: true,
                            battery,
                        });
                    }
                }

                if BluetoothFindNextDevice(find_handle, &mut info).is_err() {
                    break;
                }
            }
            let _ = BluetoothFindDeviceClose(find_handle);
        }
    }

    devices
}

pub fn start_bluetooth_provider(state: Arc<AppState>) {
    #[cfg(windows)]
    tauri::async_runtime::spawn(async move {
        let mut last = BluetoothSnapshot::default();
        let mut known_connected: HashSet<String> = HashSet::new();
        let mut first_scan = true;

        loop {
            let (enabled, perf) = {
                let s = state.settings.read().unwrap();
                (s.modules.bluetooth, s.performance_mode)
            };

            if enabled {
                let devices = tokio::task::spawn_blocking(scan_connected_bluetooth)
                    .await
                    .unwrap_or_default();

                let current_ids: HashSet<String> = devices.iter().map(|d| d.id.clone()).collect();

                if !first_scan {
                    for dev in &devices {
                        if !known_connected.contains(&dev.id) {
                            let sub = match dev.battery {
                                Some(pct) => format!("Connected · Battery {}%", pct),
                                None => "Bluetooth Connected".to_string(),
                            };
                            state.event_bus.publish(AppEvent::ActivityTriggered(ActivityBanner {
                                id: format!("bt-conn-{}", dev.id),
                                kind: "bluetooth".to_string(),
                                title: dev.name.clone(),
                                subtitle: sub,
                                accent: Some("#61DFFF".to_string()),
                                duration_ms: 4200,
                                action_path: None,
                            }));
                        }
                    }
                }
                first_scan = false;
                known_connected = current_ids;

                let snap = BluetoothSnapshot { devices };
                if snap != last {
                    last = snap.clone();
                    *state.bluetooth.write().unwrap() = snap.clone();
                    state.event_bus.publish(AppEvent::BluetoothUpdated(snap));
                }
            }

            let wait_secs = if perf { 8 } else { 4 };
            tokio::time::sleep(Duration::from_secs(wait_secs)).await;
        }
    });

    #[cfg(not(windows))]
    let _ = state;
}
