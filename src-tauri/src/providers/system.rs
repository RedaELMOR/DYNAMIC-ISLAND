use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use serde::{Deserialize, Serialize};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, Networks, RefreshKind, System};

use crate::core::events::{ActivityBanner, AppEvent};
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryInfo {
    pub present: bool,
    pub percent: u8,
    pub is_charging: bool,
    pub on_ac_power: bool,
    pub battery_saver: bool,
    pub remaining_mins: Option<u32>,
}

impl Default for BatteryInfo {
    fn default() -> Self {
        Self {
            present: false,
            percent: 100,
            is_charging: false,
            on_ac_power: true,
            battery_saver: false,
            remaining_mins: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub available: bool,
    pub name: String,
    pub percent: f32,
    pub temp_c: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub net_down_kbps: f64,
    pub net_up_kbps: f64,
    pub battery: BatteryInfo,
    pub gpu: GpuInfo,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub gpu_history: Vec<f32>,
}

impl Default for SystemSnapshot {
    fn default() -> Self {
        Self {
            cpu_percent: 0.0,
            ram_percent: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            net_down_kbps: 0.0,
            net_up_kbps: 0.0,
            battery: BatteryInfo::default(),
            gpu: GpuInfo::default(),
            cpu_history: Vec::new(),
            ram_history: Vec::new(),
            gpu_history: Vec::new(),
        }
    }
}

#[cfg(windows)]
fn read_battery() -> BatteryInfo {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut status = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut status).is_ok() };
    if !ok {
        return BatteryInfo::default();
    }

    let no_battery = (status.BatteryFlag & 128) != 0 || status.BatteryLifePercent == 255;
    if no_battery {
        return BatteryInfo {
            present: false,
            percent: 100,
            is_charging: false,
            on_ac_power: status.ACLineStatus == 1,
            battery_saver: false,
            remaining_mins: None,
        };
    }

    let is_charging = (status.BatteryFlag & 8) != 0;
    let remaining_mins = if status.BatteryLifeTime != u32::MAX && status.BatteryLifeTime > 0 {
        Some(status.BatteryLifeTime / 60)
    } else {
        None
    };

    BatteryInfo {
        present: true,
        percent: status.BatteryLifePercent.min(100),
        is_charging,
        on_ac_power: status.ACLineStatus == 1,
        battery_saver: status.SystemStatusFlag == 1,
        remaining_mins,
    }
}

#[cfg(not(windows))]
fn read_battery() -> BatteryInfo {
    BatteryInfo::default()
}

#[cfg(windows)]
mod gpu_probe {
    use super::GpuInfo;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows::core::w;
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn try_nvidia_smi() -> Option<GpuInfo> {
        let out = Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,utilization.gpu,temperature.gpu",
                "--format=csv,noheader,nounits",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let line = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()?
            .trim()
            .to_string();
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() < 3 {
            return None;
        }
        let pct = parts[1].parse::<f32>().ok()?.clamp(0.0, 100.0);
        let temp = parts[2].parse::<f32>().ok();
        Some(GpuInfo {
            available: true,
            name: parts[0].to_string(),
            percent: (pct * 10.0).round() / 10.0,
            temp_c: temp,
        })
    }

    pub struct GpuReader {
        use_nvidia: bool,
        adapter_name: String,
        pdh_query: isize,
        pdh_counter: isize,
    }

    impl GpuReader {
        pub fn new() -> Self {
            if let Some(nv) = try_nvidia_smi() {
                return Self {
                    use_nvidia: true,
                    adapter_name: nv.name,
                    pdh_query: 0,
                    pdh_counter: 0,
                };
            }

            let adapter_name = read_primary_gpu_name().unwrap_or_else(|| "Integrated GPU".to_string());
            let mut query: isize = 0;
            let mut counter: isize = 0;
            unsafe {
                if PdhOpenQueryW(None, 0, &mut query) == 0 {
                    if PdhAddEnglishCounterW(
                        query,
                        w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"),
                        0,
                        &mut counter,
                    ) == 0
                    {
                        let _ = PdhCollectQueryData(query);
                    } else {
                        let _ = PdhCloseQuery(query);
                        query = 0;
                    }
                }
            }

            Self {
                use_nvidia: false,
                adapter_name,
                pdh_query: query,
                pdh_counter: counter,
            }
        }

        pub fn sample(&self) -> GpuInfo {
            if self.use_nvidia {
                if let Some(nv) = try_nvidia_smi() {
                    return nv;
                }
            }

            if self.pdh_query != 0 && self.pdh_counter != 0 {
                unsafe {
                    if PdhCollectQueryData(self.pdh_query) == 0 {
                        let mut buf_size = 0u32;
                        let mut item_count = 0u32;
                        let _ = PdhGetFormattedCounterArrayW(
                            self.pdh_counter,
                            PDH_FMT_DOUBLE,
                            &mut buf_size,
                            &mut item_count,
                            None,
                        );
                        if buf_size > 0 && item_count > 0 {
                            let mut raw = vec![0u8; buf_size as usize];
                            let items_ptr = raw.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
                            if PdhGetFormattedCounterArrayW(
                                self.pdh_counter,
                                PDH_FMT_DOUBLE,
                                &mut buf_size,
                                &mut item_count,
                                Some(items_ptr),
                            ) == 0
                            {
                                let items = std::slice::from_raw_parts(items_ptr, item_count as usize);
                                let mut total = 0.0f64;
                                for item in items {
                                    if item.FmtValue.CStatus == 0 {
                                        let v = item.FmtValue.Anonymous.doubleValue;
                                        if v.is_finite() && v > 0.0 {
                                            total += v;
                                        }
                                    }
                                }
                                let pct = (total.clamp(0.0, 100.0) * 10.0).round() as f32 / 10.0;
                                return GpuInfo {
                                    available: true,
                                    name: self.adapter_name.clone(),
                                    percent: pct,
                                    temp_c: None,
                                };
                            }
                        }
                    }
                }
            }

            GpuInfo {
                available: !self.adapter_name.is_empty(),
                name: self.adapter_name.clone(),
                percent: 0.0,
                temp_c: None,
            }
        }
    }

    impl Drop for GpuReader {
        fn drop(&mut self) {
            if self.pdh_query != 0 {
                unsafe {
                    let _ = PdhCloseQuery(self.pdh_query);
                }
            }
        }
    }

    fn read_primary_gpu_name() -> Option<String> {
        use windows::Win32::Graphics::Gdi::{
            EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_PRIMARY_DEVICE,
        };

        unsafe {
            let mut idx = 0u32;
            loop {
                let mut dev = DISPLAY_DEVICEW {
                    cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                    ..Default::default()
                };
                if !EnumDisplayDevicesW(None, idx, &mut dev, 0).as_bool() {
                    break;
                }
                idx += 1;
                if (dev.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0 {
                    let end = dev
                        .DeviceString
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(dev.DeviceString.len());
                    let s = String::from_utf16_lossy(&dev.DeviceString[..end])
                        .trim()
                        .to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        None
    }
}

pub fn start_system_provider(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
            .with_memory(MemoryRefreshKind::nothing().with_ram());
        let mut sys = System::new_with_specifics(refresh);
        let mut networks = Networks::new_with_refreshed_list();
        #[cfg(windows)]
        let gpu_reader = gpu_probe::GpuReader::new();

        let mut cpu_hist: VecDeque<f32> = VecDeque::with_capacity(24);
        let mut ram_hist: VecDeque<f32> = VecDeque::with_capacity(24);
        let mut gpu_hist: VecDeque<f32> = VecDeque::with_capacity(24);
        let mut last_tick = Instant::now();
        let mut low_battery_notified = false;

        sys.refresh_cpu_usage();
        tokio::time::sleep(Duration::from_millis(350)).await;

        loop {
            let (enabled, gpu_enabled, base_secs, perf_mode) = {
                let s = state.settings.read().unwrap();
                (
                    s.modules.system,
                    s.modules.gpu_telemetry,
                    s.system_refresh_secs,
                    s.performance_mode,
                )
            };

            let interval_secs = if perf_mode {
                base_secs.max(4)
            } else {
                base_secs.max(1)
            };

            if enabled {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                networks.refresh(false);

                let dt = last_tick.elapsed().as_secs_f64().max(0.2);
                last_tick = Instant::now();

                let cpu_percent = (sys.global_cpu_usage() * 10.0).round() / 10.0;
                let total_mem = sys.total_memory().max(1) as f64;
                let used_mem = sys.used_memory() as f64;
                let ram_percent = ((used_mem / total_mem) * 1000.0).round() as f32 / 10.0;
                let ram_used_gb = ((used_mem / 1_073_741_824.0) * 10.0).round() as f32 / 10.0;
                let ram_total_gb = ((total_mem / 1_073_741_824.0) * 10.0).round() as f32 / 10.0;

                let mut rx_bytes: u64 = 0;
                let mut tx_bytes: u64 = 0;
                for (_iface, data) in &networks {
                    rx_bytes = rx_bytes.saturating_add(data.received());
                    tx_bytes = tx_bytes.saturating_add(data.transmitted());
                }
                let net_down_kbps = ((rx_bytes as f64) / 1024.0 / dt * 10.0).round() / 10.0;
                let net_up_kbps = ((tx_bytes as f64) / 1024.0 / dt * 10.0).round() / 10.0;

                let battery = read_battery();
                if battery.present && !battery.on_ac_power && battery.percent <= 20 {
                    if !low_battery_notified {
                        low_battery_notified = true;
                        state.event_bus.publish(AppEvent::ActivityTriggered(ActivityBanner {
                            id: format!("battery-low-{}", battery.percent),
                            kind: "battery".to_string(),
                            title: format!("Low Battery ({}%)", battery.percent),
                            subtitle: "Connect charger soon".to_string(),
                            accent: Some("#FFB86C".to_string()),
                            duration_ms: 5000,
                            action_path: None,
                        }));
                    }
                } else if battery.on_ac_power || battery.percent > 25 {
                    low_battery_notified = false;
                }

                #[cfg(windows)]
                let gpu = if gpu_enabled {
                    gpu_reader.sample()
                } else {
                    GpuInfo::default()
                };
                #[cfg(not(windows))]
                let gpu = GpuInfo::default();

                if cpu_hist.len() >= 20 {
                    cpu_hist.pop_front();
                }
                cpu_hist.push_back(cpu_percent);

                if ram_hist.len() >= 20 {
                    ram_hist.pop_front();
                }
                ram_hist.push_back(ram_percent);

                if gpu_hist.len() >= 20 {
                    gpu_hist.pop_front();
                }
                gpu_hist.push_back(gpu.percent);

                let snapshot = SystemSnapshot {
                    cpu_percent,
                    ram_percent,
                    ram_used_gb,
                    ram_total_gb,
                    net_down_kbps,
                    net_up_kbps,
                    battery,
                    gpu,
                    cpu_history: cpu_hist.iter().copied().collect(),
                    ram_history: ram_hist.iter().copied().collect(),
                    gpu_history: gpu_hist.iter().copied().collect(),
                };

                *state.system.write().unwrap() = snapshot.clone();
                state.event_bus.publish(AppEvent::SystemUpdated(snapshot));
            }

            tokio::time::sleep(Duration::from_secs(interval_secs)).await;
        }
    });
}
