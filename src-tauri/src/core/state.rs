use std::sync::{Arc, RwLock};
use serde::{Deserialize, Serialize};

use crate::core::config::AppSettings;
use crate::core::events::EventBus;
use crate::persistence::store::Storage;
use crate::providers::calendar::CalendarSnapshot;
use crate::providers::controls::ControlsSnapshot;
use crate::providers::focus::FocusSnapshot;
use crate::providers::media::MediaSnapshot;
use crate::providers::notifications::NotificationItem;
use crate::providers::system::SystemSnapshot;
use crate::providers::weather::WeatherSnapshot;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapsuleRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Default for CapsuleRect {
    fn default() -> Self {
        Self {
            x: 202.0,
            y: 10.0,
            width: 216.0,
            height: 36.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialSnapshot {
    pub settings: AppSettings,
    pub media: MediaSnapshot,
    pub controls: ControlsSnapshot,
    pub system: SystemSnapshot,
    pub weather: WeatherSnapshot,
    pub calendar: CalendarSnapshot,
    pub focus: FocusSnapshot,
    pub notifications: Vec<NotificationItem>,
    pub notification_access: String,
    pub is_fullscreen: bool,
}

pub struct AppState {
    pub storage: Arc<Storage>,
    pub event_bus: Arc<EventBus>,
    pub settings: RwLock<AppSettings>,
    pub media: RwLock<MediaSnapshot>,
    pub controls: RwLock<ControlsSnapshot>,
    pub system: RwLock<SystemSnapshot>,
    pub weather: RwLock<WeatherSnapshot>,
    pub calendar: RwLock<CalendarSnapshot>,
    pub focus: RwLock<FocusSnapshot>,
    pub notifications: RwLock<Vec<NotificationItem>>,
    pub notification_access: RwLock<String>,
    pub capsule_rect: RwLock<CapsuleRect>,
    pub is_fullscreen: RwLock<bool>,
    pub is_dragging: RwLock<bool>,
    pub allow_keyboard: RwLock<bool>,
    pub island_visible: RwLock<bool>,
}

impl AppState {
    pub fn new(storage: Arc<Storage>, event_bus: Arc<EventBus>) -> Self {
        let settings = storage.load_settings();
        let cached_weather = storage.load_weather_cache();
        let calendar_events = storage.load_calendar_events();
        let calendar = CalendarSnapshot::from_events(calendar_events);
        let launch_visible = !settings.launch_minimized;

        Self {
            storage,
            event_bus,
            settings: RwLock::new(settings),
            media: RwLock::new(MediaSnapshot::default()),
            controls: RwLock::new(ControlsSnapshot::default()),
            system: RwLock::new(SystemSnapshot::default()),
            weather: RwLock::new(cached_weather.unwrap_or_default()),
            calendar: RwLock::new(calendar),
            focus: RwLock::new(FocusSnapshot::default()),
            notifications: RwLock::new(Vec::new()),
            notification_access: RwLock::new("checking".to_string()),
            capsule_rect: RwLock::new(CapsuleRect::default()),
            is_fullscreen: RwLock::new(false),
            is_dragging: RwLock::new(false),
            allow_keyboard: RwLock::new(false),
            island_visible: RwLock::new(launch_visible),
        }
    }

    pub fn snapshot(&self) -> InitialSnapshot {
        InitialSnapshot {
            settings: self.settings.read().unwrap().clone(),
            media: self.media.read().unwrap().clone(),
            controls: self.controls.read().unwrap().clone(),
            system: self.system.read().unwrap().clone(),
            weather: self.weather.read().unwrap().clone(),
            calendar: self.calendar.read().unwrap().clone(),
            focus: self.focus.read().unwrap().clone(),
            notifications: self.notifications.read().unwrap().clone(),
            notification_access: self.notification_access.read().unwrap().clone(),
            is_fullscreen: *self.is_fullscreen.read().unwrap(),
        }
    }
}
