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
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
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
            cpu_history: Vec::new(),
            ram_history: Vec::new(),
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

    // BatteryFlag 128 indicates no system battery (desktop PC)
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

pub fn start_system_provider(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
            .with_memory(MemoryRefreshKind::nothing().with_ram());
        let mut sys = System::new_with_specifics(refresh);
        let mut networks = Networks::new_with_refreshed_list();

        let mut cpu_hist: VecDeque<f32> = VecDeque::with_capacity(24);
        let mut ram_hist: VecDeque<f32> = VecDeque::with_capacity(24);
        let mut last_tick = Instant::now();
        let mut low_battery_notified = false;

        // Prime initial CPU sample delta
        sys.refresh_cpu_usage();
        tokio::time::sleep(Duration::from_millis(350)).await;

        loop {
            let (enabled, base_secs, perf_mode) = {
                let s = state.settings.read().unwrap();
                (s.modules.system, s.system_refresh_secs, s.performance_mode)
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
                        }));
                    }
                } else if battery.on_ac_power || battery.percent > 25 {
                    low_battery_notified = false;
                }

                if cpu_hist.len() >= 20 {
                    cpu_hist.pop_front();
                }
                cpu_hist.push_back(cpu_percent);

                if ram_hist.len() >= 20 {
                    ram_hist.pop_front();
                }
                ram_hist.push_back(ram_percent);

                let snapshot = SystemSnapshot {
                    cpu_percent,
                    ram_percent,
                    ram_used_gb,
                    ram_total_gb,
                    net_down_kbps,
                    net_up_kbps,
                    battery,
                    cpu_history: cpu_hist.iter().copied().collect(),
                    ram_history: ram_hist.iter().copied().collect(),
                };

                *state.system.write().unwrap() = snapshot.clone();
                state.event_bus.publish(AppEvent::SystemUpdated(snapshot));
            }

            tokio::time::sleep(Duration::from_secs(interval_secs)).await;
        }
    });
}
