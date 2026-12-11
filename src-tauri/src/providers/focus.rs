use std::sync::Arc;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use crate::core::events::{ActivityBanner, AppEvent};
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSnapshot {
    pub active: bool,
    pub running: bool,
    pub mode: String,
    pub label: String,
    pub total_secs: u64,
    pub remaining_secs: u64,
    pub completed_sessions: u32,
}

impl Default for FocusSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            running: false,
            mode: "focus".to_string(),
            label: "Deep Focus".to_string(),
            total_secs: 25 * 60,
            remaining_secs: 25 * 60,
            completed_sessions: 0,
        }
    }
}

pub struct FocusController {
    wake: Arc<Notify>,
}

impl FocusController {
    pub fn start_or_resume(&self, state: &Arc<AppState>, duration_mins: Option<u64>, label: Option<String>) {
        let mut focus = state.focus.write().unwrap();
        if let Some(mins) = duration_mins {
            let secs = mins.clamp(1, 180) * 60;
            focus.total_secs = secs;
            focus.remaining_secs = secs;
            focus.mode = if mins <= 10 {
                "break".to_string()
            } else {
                "focus".to_string()
            };
        } else if focus.remaining_secs == 0 {
            focus.remaining_secs = focus.total_secs;
        }
        if let Some(lbl) = label {
            if !lbl.trim().is_empty() {
                focus.label = lbl.trim().to_string();
            }
        }
        focus.active = true;
        focus.running = true;
        let snap = focus.clone();
        drop(focus);

        state.event_bus.publish(AppEvent::FocusUpdated(snap));
        self.wake.notify_one();
    }

    pub fn pause(&self, state: &Arc<AppState>) {
        let mut focus = state.focus.write().unwrap();
        focus.running = false;
        let snap = focus.clone();
        drop(focus);
        state.event_bus.publish(AppEvent::FocusUpdated(snap));
    }

    pub fn reset(&self, state: &Arc<AppState>) {
        let mut focus = state.focus.write().unwrap();
        focus.running = false;
        focus.active = false;
        focus.remaining_secs = focus.total_secs;
        let snap = focus.clone();
        drop(focus);
        state.event_bus.publish(AppEvent::FocusUpdated(snap));
    }
}

pub fn start_focus_provider(state: Arc<AppState>) -> FocusController {
    let wake = Arc::new(Notify::new());
    let wake_clone = wake.clone();

    tauri::async_runtime::spawn(async move {
        loop {
            let is_running = state.focus.read().unwrap().running;
            if !is_running {
                wake_clone.notified().await;
                continue;
            }

            tokio::time::sleep(Duration::from_secs(1)).await;

            let mut completed_banner: Option<ActivityBanner> = None;
            let snap = {
                let mut focus = state.focus.write().unwrap();
                if !focus.running {
                    continue;
                }
                if focus.remaining_secs > 1 {
                    focus.remaining_secs -= 1;
                } else {
                    focus.remaining_secs = 0;
                    focus.running = false;
                    focus.active = false;
                    focus.completed_sessions = focus.completed_sessions.saturating_add(1);
                    completed_banner = Some(ActivityBanner {
                        id: format!("focus-done-{}", focus.completed_sessions),
                        kind: "focus".to_string(),
                        title: format!("{} Complete", focus.label),
                        subtitle: "Take a short breather".to_string(),
                        accent: Some("#65E6AD".to_string()),
                        duration_ms: 6000,
                        action_path: None,
                    });
                }
                focus.clone()
            };

            state.event_bus.publish(AppEvent::FocusUpdated(snap));
            if let Some(banner) = completed_banner {
                state
                    .event_bus
                    .publish(AppEvent::ActivityTriggered(banner));
            }
        }
    });

    FocusController { wake }
}
