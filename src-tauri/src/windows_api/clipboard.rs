use std::sync::Arc;
use std::time::Duration;

use crate::core::events::{ActivityBanner, AppEvent};
use crate::core::state::AppState;

pub fn start_clipboard_watcher(state: Arc<AppState>) {
    #[cfg(windows)]
    tauri::async_runtime::spawn(async move {
        use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

        let mut last_seq = unsafe { GetClipboardSequenceNumber() };

        loop {
            let (enabled, perf_mode) = {
                let s = state.settings.read().unwrap();
                (s.modules.clipboard_toast, s.performance_mode)
            };

            let seq = unsafe { GetClipboardSequenceNumber() };
            if seq != last_seq && last_seq != 0 && enabled {
                last_seq = seq;
                state.event_bus.publish(AppEvent::ActivityTriggered(ActivityBanner {
                    id: format!("clip-{}", seq),
                    kind: "clipboard".to_string(),
                    title: "Copied to Clipboard".to_string(),
                    subtitle: "Ready to paste".to_string(),
                    accent: Some("#61DFFF".to_string()),
                    duration_ms: 2400,
                }));
            } else {
                last_seq = seq;
            }

            let sleep_ms = if perf_mode { 1200 } else { 550 };
            tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
        }
    });

    #[cfg(not(windows))]
    let _ = state;
}
