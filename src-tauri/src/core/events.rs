use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

use crate::core::config::AppSettings;
use crate::providers::bluetooth::BluetoothSnapshot;
use crate::providers::calendar::CalendarSnapshot;
use crate::providers::controls::{ControlsHudEvent, ControlsSnapshot};
use crate::providers::downloads::DownloadSnapshot;
use crate::providers::focus::FocusSnapshot;
use crate::providers::media::MediaSnapshot;
use crate::providers::notifications::NotificationItem;
use crate::providers::system::SystemSnapshot;
use crate::providers::weather::WeatherSnapshot;
use crate::windows_api::clipboard::ClipboardEntry;
use crate::windows_api::privacy::PrivacySnapshot;
use crate::windows_api::tools::ShelfFile;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityBanner {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub accent: Option<String>,
    pub duration_ms: u64,
    #[serde(default)]
    pub action_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum AppEvent {
    MediaUpdated(MediaSnapshot),
    SpectrumUpdated([f32; 8]),
    ControlsUpdated(ControlsSnapshot),
    ControlsHudTriggered(ControlsHudEvent),
    SystemUpdated(SystemSnapshot),
    WeatherUpdated(WeatherSnapshot),
    BluetoothUpdated(BluetoothSnapshot),
    PrivacyUpdated(PrivacySnapshot),
    DownloadsUpdated(DownloadSnapshot),
    ClipboardUpdated(Vec<ClipboardEntry>),
    ShelfUpdated(Vec<ShelfFile>),
    NotesUpdated(String),
    HotkeyTriggered(String),
    NotificationReceived(NotificationItem),
    NotificationsCleared,
    CalendarUpdated(CalendarSnapshot),
    FocusUpdated(FocusSnapshot),
    ActivityTriggered(ActivityBanner),
    SettingsUpdated(AppSettings),
    FullscreenChanged(bool),
}

pub struct EventBus {
    tx: broadcast::Sender<AppEvent>,
    app_handle: AppHandle,
}

impl EventBus {
    pub fn new(app_handle: AppHandle) -> Self {
        let (tx, _) = broadcast::channel(128);
        Self { tx, app_handle }
    }

    pub fn publish(&self, event: AppEvent) {
        let _ = self.tx.send(event.clone());
        let event_name = match &event {
            AppEvent::MediaUpdated(_) => "island://media",
            AppEvent::SpectrumUpdated(_) => "island://spectrum",
            AppEvent::ControlsUpdated(_) => "island://controls",
            AppEvent::ControlsHudTriggered(_) => "island://controls-hud",
            AppEvent::SystemUpdated(_) => "island://system",
            AppEvent::WeatherUpdated(_) => "island://weather",
            AppEvent::BluetoothUpdated(_) => "island://bluetooth",
            AppEvent::PrivacyUpdated(_) => "island://privacy",
            AppEvent::DownloadsUpdated(_) => "island://downloads",
            AppEvent::ClipboardUpdated(_) => "island://clipboard",
            AppEvent::ShelfUpdated(_) => "island://shelf",
            AppEvent::NotesUpdated(_) => "island://notes",
            AppEvent::HotkeyTriggered(_) => "island://hotkey",
            AppEvent::NotificationReceived(_) => "island://notification",
            AppEvent::NotificationsCleared => "island://notifications-cleared",
            AppEvent::CalendarUpdated(_) => "island://calendar",
            AppEvent::FocusUpdated(_) => "island://focus",
            AppEvent::ActivityTriggered(_) => "island://activity",
            AppEvent::SettingsUpdated(_) => "island://settings",
            AppEvent::FullscreenChanged(_) => "island://fullscreen",
        };
        let _ = self.app_handle.emit(event_name, &event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.tx.subscribe()
    }
}
