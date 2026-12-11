use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::core::events::AppEvent;
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaSnapshot {
    pub has_session: bool,
    pub is_playing: bool,
    pub status: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub artwork_data_url: Option<String>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub can_play_pause: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub updated_at_ms: u64,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            has_session: false,
            is_playing: false,
            status: "closed".to_string(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            source_app: String::new(),
            artwork_data_url: None,
            position_secs: 0.0,
            duration_secs: 0.0,
            can_play_pause: false,
            can_next: false,
            can_previous: false,
            updated_at_ms: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum MediaCommand {
    Refresh,
    PlayPause,
    Next,
    Previous,
    Seek(f64),
}

pub struct MediaController {
    tx: mpsc::UnboundedSender<MediaCommand>,
}

impl MediaController {
    pub fn send(&self, cmd: MediaCommand) -> Result<(), String> {
        self.tx.send(cmd).map_err(|e| e.to_string())
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn format_source_app(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("spotify") {
        return "Spotify".to_string();
    }
    if lower.contains("applemusic") || lower.contains("apple.music") {
        return "Apple Music".to_string();
    }
    if lower.contains("chrome") {
        return "Chrome".to_string();
    }
    if lower.contains("msedge") || lower.contains("edge") {
        return "Edge".to_string();
    }
    if lower.contains("firefox") {
        return "Firefox".to_string();
    }
    if lower.contains("brave") {
        return "Brave".to_string();
    }
    if lower.contains("vlc") {
        return "VLC".to_string();
    }
    if lower.contains("foobar") {
        return "foobar2000".to_string();
    }
    if lower.contains("tidal") {
        return "TIDAL".to_string();
    }
    if lower.contains("zunemusic") || lower.contains("mediaplayer") {
        return "Media Player".to_string();
    }
    let trimmed = raw
        .rsplit(['\\', '/', '!'])
        .next()
        .unwrap_or(raw)
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE");
    if trimmed.is_empty() {
        "Media".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(windows)]
mod win_gsmtc {
    use super::*;
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
    use windows::Foundation::TypedEventHandler;
    use windows::Media::Control::{
        CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    struct CachedArtwork {
        track_key: String,
        data_url: Option<String>,
    }

    fn read_thumbnail(thumb_ref: &IRandomAccessStreamReference) -> Option<String> {
        let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > 4 * 1024 * 1024 {
            return None;
        }
        let content_type = stream
            .ContentType()
            .ok()
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "image/png".to_string());

        let reader = DataReader::CreateDataReader(&stream).ok()?;
        let loaded = reader.LoadAsync(size as u32).ok()?.get().ok()? as usize;
        if loaded == 0 {
            return None;
        }
        let mut bytes = vec![0u8; loaded];
        reader.ReadBytes(&mut bytes).ok()?;
        let _ = reader.Close();

        let encoded = BASE64.encode(&bytes);
        Some(format!("data:{};base64,{}", content_type, encoded))
    }

    fn read_session_snapshot(
        session: &GlobalSystemMediaTransportControlsSession,
        cache: &mut CachedArtwork,
    ) -> MediaSnapshot {
        let source_raw = session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let source_app = format_source_app(&source_raw);

        let (is_playing, status, can_play_pause, can_next, can_previous) =
            match session.GetPlaybackInfo() {
                Ok(info) => {
                    let st = info
                        .PlaybackStatus()
                        .unwrap_or(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed);
                    let playing =
                        st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                    let status_str = match st {
                        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => {
                            "playing"
                        }
                        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => "paused",
                        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped => {
                            "stopped"
                        }
                        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing => {
                            "changing"
                        }
                        _ => "closed",
                    };
                    let (pp, nx, pv) = match info.Controls() {
                        Ok(c) => (
                            c.IsPlayPauseToggleEnabled().unwrap_or(true),
                            c.IsNextEnabled().unwrap_or(true),
                            c.IsPreviousEnabled().unwrap_or(true),
                        ),
                        Err(_) => (true, true, true),
                    };
                    (playing, status_str.to_string(), pp, nx, pv)
                }
                Err(_) => (false, "stopped".to_string(), true, true, true),
            };

        let (position_secs, duration_secs) = match session.GetTimelineProperties() {
            Ok(tl) => {
                let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
                let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
                let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
                let dur_ticks = (end - start).max(0);
                let pos_ticks = (pos - start).max(0).min(dur_ticks.max(pos));
                (
                    (pos_ticks as f64) / 10_000_000.0,
                    (dur_ticks as f64) / 10_000_000.0,
                )
            }
            Err(_) => (0.0, 0.0),
        };

        let (title, artist, album, artwork_data_url) = match session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
        {
            Ok(props) => {
                let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
                let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
                let album = props
                    .AlbumTitle()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let key = format!("{}|{}|{}|{}", source_app, title, artist, album);
                let artwork = if cache.track_key == key {
                    cache.data_url.clone()
                } else {
                    let fetched = props
                        .Thumbnail()
                        .ok()
                        .and_then(|t| read_thumbnail(&t));
                    cache.track_key = key;
                    cache.data_url = fetched.clone();
                    fetched
                };
                (title, artist, album, artwork)
            }
            Err(_) => (String::new(), String::new(), String::new(), None),
        };

        let has_session = !title.is_empty() || is_playing;

        MediaSnapshot {
            has_session,
            is_playing,
            status,
            title,
            artist,
            album,
            source_app,
            artwork_data_url,
            position_secs,
            duration_secs,
            can_play_pause,
            can_next,
            can_previous,
            updated_at_ms: now_ms(),
        }
    }

    pub fn spawn_worker(
        state: Arc<AppState>,
        mut rx: mpsc::UnboundedReceiver<MediaCommand>,
        tx_notify: mpsc::UnboundedSender<MediaCommand>,
    ) {
        std::thread::Builder::new()
            .name("gsmtc-worker".to_string())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }

                let manager = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    .and_then(|op| op.get())
                {
                    Ok(m) => m,
                    Err(err) => {
                        warn!("GSMTC unavailable: {}", err);
                        return;
                    }
                };

                let tx_session = tx_notify.clone();
                let _ = manager.CurrentSessionChanged(&TypedEventHandler::<
                    GlobalSystemMediaTransportControlsSessionManager,
                    CurrentSessionChangedEventArgs,
                >::new(move |_, _| {
                    let _ = tx_session.send(MediaCommand::Refresh);
                    Ok(())
                }));

                let mut artwork_cache = CachedArtwork {
                    track_key: String::new(),
                    data_url: None,
                };
                let mut last_snapshot = MediaSnapshot::default();

                let sync_now = |state: &Arc<AppState>,
                                cache: &mut CachedArtwork,
                                last_snapshot: &mut MediaSnapshot| {
                    if !state.settings.read().unwrap().modules.media {
                        if last_snapshot.has_session {
                            *last_snapshot = MediaSnapshot::default();
                            *state.media.write().unwrap() = last_snapshot.clone();
                            state
                                .event_bus
                                .publish(AppEvent::MediaUpdated(last_snapshot.clone()));
                        }
                        return;
                    }

                    let next_snap = match manager.GetCurrentSession() {
                        Ok(session) => read_session_snapshot(&session, cache),
                        Err(_) => {
                            cache.track_key.clear();
                            cache.data_url = None;
                            MediaSnapshot::default()
                        }
                    };

                    let changed = next_snap.has_session != last_snapshot.has_session
                        || next_snap.is_playing != last_snapshot.is_playing
                        || next_snap.title != last_snapshot.title
                        || next_snap.artist != last_snapshot.artist
                        || next_snap.source_app != last_snapshot.source_app
                        || (next_snap.position_secs - last_snapshot.position_secs).abs() >= 1.0
                        || (next_snap.duration_secs - last_snapshot.duration_secs).abs() >= 1.0
                        || next_snap.artwork_data_url.is_some()
                            != last_snapshot.artwork_data_url.is_some();

                    if changed {
                        *last_snapshot = next_snap.clone();
                        *state.media.write().unwrap() = next_snap.clone();
                        state.event_bus.publish(AppEvent::MediaUpdated(next_snap));
                    }
                };

                sync_now(&state, &mut artwork_cache, &mut last_snapshot);

                loop {
                    let poll_interval = if last_snapshot.is_playing {
                        Duration::from_millis(950)
                    } else {
                        Duration::from_millis(2500)
                    };

                    let cmd = match rx.try_recv() {
                        Ok(c) => Some(c),
                        Err(_) => {
                            std::thread::sleep(Duration::from_millis(120).min(poll_interval));
                            rx.try_recv().ok()
                        }
                    };

                    if let Some(command) = cmd {
                        match command {
                            MediaCommand::Refresh => {
                                sync_now(&state, &mut artwork_cache, &mut last_snapshot);
                            }
                            MediaCommand::PlayPause => {
                                if let Ok(session) = manager.GetCurrentSession() {
                                    let _ = session
                                        .TryTogglePlayPauseAsync()
                                        .and_then(|op| op.get());
                                    std::thread::sleep(Duration::from_millis(120));
                                    sync_now(&state, &mut artwork_cache, &mut last_snapshot);
                                }
                            }
                            MediaCommand::Next => {
                                if let Ok(session) = manager.GetCurrentSession() {
                                    let _ = session
                                        .TrySkipNextAsync()
                                        .and_then(|op| op.get());
                                    std::thread::sleep(Duration::from_millis(180));
                                    sync_now(&state, &mut artwork_cache, &mut last_snapshot);
                                }
                            }
                            MediaCommand::Previous => {
                                if let Ok(session) = manager.GetCurrentSession() {
                                    let _ = session
                                        .TrySkipPreviousAsync()
                                        .and_then(|op| op.get());
                                    std::thread::sleep(Duration::from_millis(180));
                                    sync_now(&state, &mut artwork_cache, &mut last_snapshot);
                                }
                            }
                            MediaCommand::Seek(secs) => {
                                if let Ok(session) = manager.GetCurrentSession() {
                                    let ticks = (secs.max(0.0) * 10_000_000.0) as i64;
                                    let _ = session
                                        .TryChangePlaybackPositionAsync(ticks)
                                        .and_then(|op| op.get());
                                    std::thread::sleep(Duration::from_millis(120));
                                    sync_now(&state, &mut artwork_cache, &mut last_snapshot);
                                }
                            }
                        }
                    } else {
                        let elapsed = now_ms().saturating_sub(last_snapshot.updated_at_ms);
                        if elapsed >= poll_interval.as_millis() as u64 {
                            sync_now(&state, &mut artwork_cache, &mut last_snapshot);
                            debug!("gsmtc periodic sync");
                        }
                    }
                }
            })
            .ok();
    }
}

pub fn start_media_provider(state: Arc<AppState>) -> MediaController {
    let (tx, rx) = mpsc::unbounded_channel();
    #[cfg(windows)]
    {
        win_gsmtc::spawn_worker(state, rx, tx.clone());
    }
    #[cfg(not(windows))]
    {
        let _ = (state, rx);
    }
    MediaController { tx }
}
