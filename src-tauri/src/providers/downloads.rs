use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};

use crate::core::events::{ActivityBanner, AppEvent};
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveDownload {
    pub id: String,
    pub filename: String,
    pub path: String,
    pub bytes_downloaded: u64,
    pub speed_kbps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompletedDownload {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub finished_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSnapshot {
    pub active: Vec<ActiveDownload>,
    pub recent: Vec<CompletedDownload>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn strip_partial_suffix(name: &str) -> Option<String> {
    for suffix in [".crdownload", ".part", ".opdownload", ".download"] {
        if let Some(base) = name.strip_suffix(suffix) {
            if !base.is_empty() {
                return Some(base.to_string());
            }
        }
    }
    None
}

pub fn start_downloads_provider(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let Some(dl_dir): Option<PathBuf> = dirs::download_dir() else {
            return;
        };

        let mut tracked: HashMap<String, (u64, Instant, String)> = HashMap::new();
        let mut recent: Vec<CompletedDownload> = Vec::new();
        let mut last_snap = DownloadSnapshot::default();

        loop {
            let (enabled, perf) = {
                let s = state.settings.read().unwrap();
                (s.modules.downloads, s.performance_mode)
            };

            if enabled {
                let mut current_partials: HashMap<String, (PathBuf, u64, String)> = HashMap::new();
                if let Ok(entries) = fs::read_dir(&dl_dir) {
                    for entry in entries.flatten() {
                        let fname = entry.file_name().to_string_lossy().to_string();
                        if let Some(clean_name) = strip_partial_suffix(&fname) {
                            if let Ok(meta) = entry.metadata() {
                                let recently_modified = meta
                                    .modified()
                                    .ok()
                                    .and_then(|t| t.elapsed().ok())
                                    .map(|e| e.as_secs() <= 15)
                                    .unwrap_or(false);
                                if meta.is_file() && recently_modified {
                                    current_partials.insert(
                                        fname,
                                        (entry.path(), meta.len(), clean_name),
                                    );
                                }
                            }
                        }
                    }
                }

                // Detect completed downloads when partial file disappears and final file exists
                let mut finished_keys = Vec::new();
                for (key, (_, _, clean_name)) in &tracked {
                    if !current_partials.contains_key(key) {
                        finished_keys.push((key.clone(), clean_name.clone()));
                    }
                }
                for (key, clean_name) in finished_keys {
                    tracked.remove(&key);
                    let final_path = dl_dir.join(&clean_name);
                    if let Ok(meta) = fs::metadata(&final_path) {
                        let path_str = final_path.to_string_lossy().to_string();
                        recent.insert(
                            0,
                            CompletedDownload {
                                filename: clean_name.clone(),
                                path: path_str.clone(),
                                size_bytes: meta.len(),
                                finished_at_ms: now_ms(),
                            },
                        );
                        recent.truncate(8);

                        state.event_bus.publish(AppEvent::ActivityTriggered(ActivityBanner {
                            id: format!("dl-done-{}", now_ms()),
                            kind: "download".to_string(),
                            title: "Download Complete".to_string(),
                            subtitle: clean_name,
                            accent: Some("#65E6AD".to_string()),
                            duration_ms: 5200,
                            action_path: Some(path_str),
                        }));
                    }
                }

                let now = Instant::now();
                let mut active = Vec::new();
                for (raw_name, (path, bytes, clean_name)) in current_partials {
                    let speed_kbps = match tracked.get(&raw_name) {
                        Some((prev_bytes, prev_time, _)) => {
                            let dt = now.duration_since(*prev_time).as_secs_f64().max(0.2);
                            let diff = bytes.saturating_sub(*prev_bytes) as f64;
                            ((diff / 1024.0 / dt) * 10.0).round() / 10.0
                        }
                        None => 0.0,
                    };
                    tracked.insert(raw_name.clone(), (bytes, now, clean_name.clone()));
                    active.push(ActiveDownload {
                        id: raw_name,
                        filename: clean_name,
                        path: path.to_string_lossy().to_string(),
                        bytes_downloaded: bytes,
                        speed_kbps,
                    });
                }

                let snap = DownloadSnapshot {
                    active,
                    recent: recent.clone(),
                };
                if snap != last_snap {
                    last_snap = snap.clone();
                    *state.downloads.write().unwrap() = snap.clone();
                    state.event_bus.publish(AppEvent::DownloadsUpdated(snap));
                }
            }

            let sleep_ms = if !last_snap.active.is_empty() {
                900
            } else if perf {
                3200
            } else {
                1800
            };
            tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
        }
    });
}
