use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::core::events::AppEvent;
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationItem {
    pub id: String,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub timestamp_ms: u64,
    pub group_count: u32,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn push_notification(
    state: &Arc<AppState>,
    app_name: String,
    title: String,
    body: String,
    external_id: Option<String>,
) -> Option<NotificationItem> {
    let prefs = {
        let s = state.settings.read().unwrap();
        if !s.modules.notifications || !s.notifications.enabled {
            return None;
        }
        s.notifications.clone()
    };

    let now = now_ms();
    let display_body = if prefs.privacy_mode {
        "Notification content hidden".to_string()
    } else {
        body
    };

    let mut list = state.notifications.write().unwrap();

    // Deduplicate identical notifications arriving within the configured window
    let dedup_ms = prefs.deduplicate_window_secs * 1000;
    if list.iter().any(|existing| {
        existing.app_name == app_name
            && existing.title == title
            && existing.body == display_body
            && now.saturating_sub(existing.timestamp_ms) <= dedup_ms
    }) {
        return None;
    }

    let item = if prefs.group_by_app {
        if let Some(pos) = list.iter().position(|n| n.app_name == app_name) {
            let prev = list.remove(pos);
            NotificationItem {
                id: external_id.unwrap_or_else(|| format!("notif-{}", now)),
                app_name,
                title,
                body: display_body,
                timestamp_ms: now,
                group_count: prev.group_count.saturating_add(1),
            }
        } else {
            NotificationItem {
                id: external_id.unwrap_or_else(|| format!("notif-{}", now)),
                app_name,
                title,
                body: display_body,
                timestamp_ms: now,
                group_count: 1,
            }
        }
    } else {
        NotificationItem {
            id: external_id.unwrap_or_else(|| format!("notif-{}", now)),
            app_name,
            title,
            body: display_body,
            timestamp_ms: now,
            group_count: 1,
        }
    };

    list.insert(0, item.clone());
    if list.len() > 25 {
        list.truncate(25);
    }
    drop(list);

    state
        .event_bus
        .publish(AppEvent::NotificationReceived(item.clone()));
    Some(item)
}

pub fn dismiss_notification(state: &Arc<AppState>, id: &str) {
    let mut list = state.notifications.write().unwrap();
    list.retain(|n| n.id != id);
}

pub fn clear_notifications(state: &Arc<AppState>) {
    state.notifications.write().unwrap().clear();
    state.event_bus.publish(AppEvent::NotificationsCleared);
}

pub fn start_notification_provider(state: Arc<AppState>) {
    #[cfg(windows)]
    std::thread::Builder::new()
        .name("win-notifications".to_string())
        .spawn(move || {
            use windows::UI::Notifications::KnownNotificationBindings;
            use windows::UI::Notifications::Management::{
                UserNotificationListener, UserNotificationListenerAccessStatus,
            };
            use windows::UI::Notifications::NotificationKinds;
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }

            let listener = match UserNotificationListener::Current() {
                Ok(l) => l,
                Err(_) => {
                    *state.notification_access.write().unwrap() = "unavailable".to_string();
                    return;
                }
            };

            let status = listener
                .GetAccessStatus()
                .unwrap_or(UserNotificationListenerAccessStatus::Unspecified);

            let access_str = match status {
                UserNotificationListenerAccessStatus::Allowed => "allowed",
                UserNotificationListenerAccessStatus::Denied => "denied",
                _ => {
                    // Attempt requesting access once; unpackaged apps may return Denied or Unspecified
                    match listener.RequestAccessAsync().and_then(|op| op.get()) {
                        Ok(UserNotificationListenerAccessStatus::Allowed) => "allowed",
                        Ok(UserNotificationListenerAccessStatus::Denied) => "denied",
                        _ => "restricted",
                    }
                }
            };

            info!("Windows notification listener status: {}", access_str);
            *state.notification_access.write().unwrap() = access_str.to_string();

            if access_str != "allowed" {
                return;
            }

            let mut seen_ids: HashMap<u32, u64> = HashMap::new();
            loop {
                if let Ok(notifs) = listener
                    .GetNotificationsAsync(NotificationKinds::Toast)
                    .and_then(|op| op.get())
                {
                    let count = notifs.Size().unwrap_or(0);
                    for i in 0..count {
                        if let Ok(n) = notifs.GetAt(i) {
                            let id = n.Id().unwrap_or(0);
                            if seen_ids.contains_key(&id) {
                                continue;
                            }
                            seen_ids.insert(id, now_ms());

                            let app_name = n
                                .AppInfo()
                                .ok()
                                .and_then(|info| info.DisplayInfo().ok())
                                .and_then(|d| d.DisplayName().ok())
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| "Windows".to_string());

                            let (title, body) = n
                                .Notification()
                                .ok()
                                .and_then(|notif| notif.Visual().ok())
                                .and_then(|visual| {
                                    KnownNotificationBindings::ToastGeneric()
                                        .ok()
                                        .and_then(|k| visual.GetBinding(&k).ok())
                                })
                                .and_then(|binding| binding.GetTextElements().ok())
                                .map(|elems| {
                                    let t = elems
                                        .GetAt(0)
                                        .ok()
                                        .and_then(|e| e.Text().ok())
                                        .map(|s| s.to_string())
                                        .unwrap_or_default();
                                    let b = elems
                                        .GetAt(1)
                                        .ok()
                                        .and_then(|e| e.Text().ok())
                                        .map(|s| s.to_string())
                                        .unwrap_or_default();
                                    (t, b)
                                })
                                .unwrap_or_else(|| (app_name.clone(), String::new()));

                            if !title.is_empty() || !body.is_empty() {
                                debug!("captured Windows toast from {}", app_name);
                                push_notification(
                                    &state,
                                    app_name,
                                    title,
                                    body,
                                    Some(format!("win-{}", id)),
                                );
                            }
                        }
                    }
                }

                if seen_ids.len() > 200 {
                    let cutoff = now_ms().saturating_sub(3_600_000);
                    seen_ids.retain(|_, ts| *ts >= cutoff);
                }

                std::thread::sleep(Duration::from_millis(1500));
            }
        })
        .ok();

    #[cfg(not(windows))]
    {
        *state.notification_access.write().unwrap() = "unavailable".to_string();
    }
}
