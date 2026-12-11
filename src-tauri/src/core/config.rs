use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct EnabledModules {
    pub media: bool,
    pub juice_wrld: bool,
    pub lyrics: bool,
    pub audio_visualizer: bool,
    pub adaptive_glow: bool,
    pub controls: bool,
    pub shelf: bool,
    pub weather: bool,
    pub system: bool,
    pub gpu_telemetry: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus: bool,
    pub clipboard_toast: bool,
    pub downloads: bool,
    pub bluetooth: bool,
    pub privacy_dots: bool,
    pub hotkeys: bool,
}

impl Default for EnabledModules {
    fn default() -> Self {
        Self {
            media: true,
            juice_wrld: true,
            lyrics: true,
            audio_visualizer: true,
            adaptive_glow: true,
            controls: true,
            shelf: true,
            weather: true,
            system: true,
            gpu_telemetry: true,
            notifications: true,
            calendar: true,
            focus: true,
            clipboard_toast: true,
            downloads: true,
            bluetooth: true,
            privacy_dots: true,
            hotkeys: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemMetricsVisibility {
    pub cpu: bool,
    pub ram: bool,
    pub gpu: bool,
    pub network: bool,
    pub battery: bool,
}

impl Default for SystemMetricsVisibility {
    fn default() -> Self {
        Self {
            cpu: true,
            ram: true,
            gpu: true,
            network: true,
            battery: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationPrefs {
    pub enabled: bool,
    pub duration_secs: u64,
    pub privacy_mode: bool,
    pub group_by_app: bool,
    pub deduplicate_window_secs: u64,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            duration_secs: 5,
            privacy_mode: false,
            group_by_app: true,
            deduplicate_window_secs: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WeatherConfig {
    pub location_query: String,
    pub unit: String,
    pub refresh_interval_mins: u64,
    pub auto_detect: bool,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            location_query: "San Francisco".to_string(),
            unit: "celsius".to_string(),
            refresh_interval_mins: 15,
            auto_detect: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub start_with_windows: bool,
    pub launch_minimized: bool,
    pub theme: String,
    pub accent_color: String,
    pub idle_width: u32,
    pub idle_height: u32,
    pub vertical_offset: i32,
    pub horizontal_offset: i32,
    pub monitor_index: usize,
    pub hide_in_fullscreen: bool,
    pub animation_intensity: String,
    pub performance_mode: bool,
    pub system_refresh_secs: u64,
    pub use_24h_clock: bool,
    pub modules: EnabledModules,
    pub system_metrics: SystemMetricsVisibility,
    pub notifications: NotificationPrefs,
    pub weather: WeatherConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            launch_minimized: false,
            theme: "obsidian".to_string(),
            accent_color: "#9B7BFF".to_string(),
            idle_width: 216,
            idle_height: 36,
            vertical_offset: 10,
            horizontal_offset: 0,
            monitor_index: 0,
            hide_in_fullscreen: true,
            animation_intensity: "fluid".to_string(),
            performance_mode: false,
            system_refresh_secs: 2,
            use_24h_clock: true,
            modules: EnabledModules::default(),
            system_metrics: SystemMetricsVisibility::default(),
            notifications: NotificationPrefs::default(),
            weather: WeatherConfig::default(),
        }
    }
}

impl AppSettings {
    pub fn sanitized(mut self) -> Self {
        self.idle_width = self.idle_width.clamp(160, 340);
        self.idle_height = self.idle_height.clamp(30, 52);
        self.vertical_offset = self.vertical_offset.clamp(0, 120);
        self.horizontal_offset = self.horizontal_offset.clamp(-800, 800);
        self.system_refresh_secs = self.system_refresh_secs.clamp(1, 30);
        self.notifications.duration_secs = self.notifications.duration_secs.clamp(2, 20);
        self.weather.refresh_interval_mins = self.weather.refresh_interval_mins.clamp(5, 120);
        self
    }
}
