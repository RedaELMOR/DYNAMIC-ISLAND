pub mod core;
pub mod persistence;
pub mod providers;
pub mod windows_api;

use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, DragDropEvent, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};
use tokio::sync::Notify;
use tracing::{info, warn};

use crate::core::config::AppSettings;
use crate::core::events::{ActivityBanner, AppEvent, EventBus};
use crate::core::state::{AppState, CapsuleRect, InitialSnapshot};
use crate::persistence::store::Storage;
use crate::providers::bluetooth::start_bluetooth_provider;
use crate::providers::calendar::{
    add_calendar_event, delete_calendar_event, parse_ics_events, start_calendar_provider,
    CalendarSnapshot,
};
use crate::providers::controls::{start_controls_provider, ControlsCommand, ControlsController};
use crate::providers::downloads::start_downloads_provider;
use crate::providers::focus::{start_focus_provider, FocusController};
use crate::providers::juicewrld::{
    fetch_random_track, search_tracks, JuiceSearchResult, JuiceTrack,
};
use crate::providers::media::{start_media_provider, MediaCommand, MediaController};
use crate::providers::notifications::{
    clear_notifications, dismiss_notification, push_notification, start_notification_provider,
    NotificationItem,
};
use crate::providers::spectrum::start_spectrum_provider;
use crate::providers::system::start_system_provider;
use crate::providers::weather::start_weather_provider;
use crate::windows_api::clipboard::{start_clipboard_watcher, write_clipboard_text};
use crate::windows_api::fullscreen::start_fullscreen_watcher;
use crate::windows_api::hotkeys::start_hotkey_listener;
use crate::windows_api::overlay::{
    configure_overlay_window, list_monitors, position_overlay_window, set_keyboard_input_enabled,
    start_hit_test_loop, MonitorInfoDto,
};
use crate::windows_api::privacy::start_privacy_watcher;
use crate::windows_api::startup::set_startup_enabled;
use crate::windows_api::tools::{
    add_files_to_shelf, clear_shelf, launch_eyedropper_picker, open_with_shell,
    remove_file_from_shelf, reveal_file_in_explorer, save_notes, trigger_windows_snip, ShelfFile,
};

struct RuntimeHandles {
    state: Arc<AppState>,
    media: MediaController,
    controls: ControlsController,
    focus: FocusController,
    weather_refresh: Arc<Notify>,
}

fn open_or_focus_settings(app: &AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("settings") {
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title("Neon Island — Settings")
        .inner_size(800.0, 600.0)
        .min_inner_size(680.0, 500.0)
        .decorations(false)
        .resizable(true)
        .center()
        .focused(true)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn toggle_island(app: &AppHandle, state: &Arc<AppState>) {
    if let Some(win) = app.get_webview_window("island") {
        let mut vis = state.island_visible.write().unwrap();
        *vis = !*vis;
        if *vis {
            let _ = win.show();
            let settings = state.settings.read().unwrap().clone();
            position_overlay_window(&win, &settings);
        } else {
            let _ = win.hide();
        }
    }
}

#[tauri::command]
fn get_initial_snapshot(handles: State<'_, RuntimeHandles>) -> InitialSnapshot {
    handles.state.snapshot()
}

#[tauri::command]
fn list_available_monitors() -> Vec<MonitorInfoDto> {
    list_monitors()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    handles: State<'_, RuntimeHandles>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let clean = settings.sanitized();
    let prev = handles.state.settings.read().unwrap().clone();

    if clean.start_with_windows != prev.start_with_windows {
        if let Err(err) = set_startup_enabled(clean.start_with_windows) {
            warn!("startup registry update failed: {}", err);
        }
    }

    handles.state.storage.save_settings(&clean)?;
    *handles.state.settings.write().unwrap() = clean.clone();

    if clean.monitor_index != prev.monitor_index
        || clean.horizontal_offset != prev.horizontal_offset
    {
        if let Some(win) = app.get_webview_window("island") {
            position_overlay_window(&win, &clean);
        }
    }

    if clean.weather != prev.weather || clean.modules.weather != prev.modules.weather {
        handles.weather_refresh.notify_one();
    }

    if clean.modules.media != prev.modules.media {
        let _ = handles.media.send(MediaCommand::Refresh);
    }

    handles
        .state
        .event_bus
        .publish(AppEvent::SettingsUpdated(clean.clone()));
    Ok(clean)
}

#[tauri::command]
fn reset_settings(
    app: AppHandle,
    handles: State<'_, RuntimeHandles>,
) -> Result<AppSettings, String> {
    update_settings(app, handles, AppSettings::default())
}

#[tauri::command]
fn update_capsule_rect(handles: State<'_, RuntimeHandles>, rect: CapsuleRect) {
    *handles.state.capsule_rect.write().unwrap() = rect;
}

#[tauri::command]
fn set_dragging_state(handles: State<'_, RuntimeHandles>, dragging: bool) {
    *handles.state.is_dragging.write().unwrap() = dragging;
}

#[tauri::command]
fn set_allow_keyboard_input(app: AppHandle, handles: State<'_, RuntimeHandles>, allow: bool) {
    *handles.state.allow_keyboard.write().unwrap() = allow;
    if let Some(win) = app.get_webview_window("island") {
        set_keyboard_input_enabled(&win, allow);
    }
}

#[tauri::command]
async fn juice_random_song() -> Result<JuiceTrack, String> {
    fetch_random_track().await
}

#[tauri::command]
async fn juice_search_songs(
    query: String,
    category: Option<String>,
    page: Option<u32>,
) -> Result<JuiceSearchResult, String> {
    search_tracks(query, category, page).await
}

#[tauri::command]
fn set_horizontal_offset(
    app: AppHandle,
    handles: State<'_, RuntimeHandles>,
    offset: i32,
    persist: bool,
) -> Result<i32, String> {
    let snapped = if offset.abs() <= 14 {
        0
    } else {
        offset.clamp(-800, 800)
    };

    let updated = {
        let mut s = handles.state.settings.write().unwrap();
        s.horizontal_offset = snapped;
        s.clone()
    };

    if let Some(win) = app.get_webview_window("island") {
        position_overlay_window(&win, &updated);
    }

    if persist {
        handles.state.storage.save_settings(&updated)?;
        handles
            .state
            .event_bus
            .publish(AppEvent::SettingsUpdated(updated));
    }

    Ok(snapped)
}

#[tauri::command]
fn media_play_pause(handles: State<'_, RuntimeHandles>) -> Result<(), String> {
    handles.media.send(MediaCommand::PlayPause)
}

#[tauri::command]
fn media_next(handles: State<'_, RuntimeHandles>) -> Result<(), String> {
    handles.media.send(MediaCommand::Next)
}

#[tauri::command]
fn media_previous(handles: State<'_, RuntimeHandles>) -> Result<(), String> {
    handles.media.send(MediaCommand::Previous)
}

#[tauri::command]
fn media_seek(handles: State<'_, RuntimeHandles>, position_secs: f64) -> Result<(), String> {
    handles.media.send(MediaCommand::Seek(position_secs))
}

#[tauri::command]
fn media_refresh(handles: State<'_, RuntimeHandles>) -> Result<(), String> {
    handles.media.send(MediaCommand::Refresh)
}

#[tauri::command]
fn set_system_volume(handles: State<'_, RuntimeHandles>, volume: u8) -> Result<(), String> {
    handles.controls.send(ControlsCommand::SetVolume(volume))
}

#[tauri::command]
fn toggle_system_mute(handles: State<'_, RuntimeHandles>) -> Result<(), String> {
    handles.controls.send(ControlsCommand::ToggleMute)
}

#[tauri::command]
fn toggle_mic_mute(handles: State<'_, RuntimeHandles>) -> Result<(), String> {
    handles.controls.send(ControlsCommand::ToggleMicMute)
}

#[tauri::command]
fn set_screen_brightness(handles: State<'_, RuntimeHandles>, brightness: u8) -> Result<(), String> {
    handles
        .controls
        .send(ControlsCommand::SetBrightness(brightness))
}

#[tauri::command]
fn refresh_controls(handles: State<'_, RuntimeHandles>) -> Result<(), String> {
    handles.controls.send(ControlsCommand::Refresh)
}

#[tauri::command]
fn refresh_weather(handles: State<'_, RuntimeHandles>) {
    handles.weather_refresh.notify_one();
}

#[tauri::command]
fn copy_clipboard_item(text: String) -> Result<(), String> {
    write_clipboard_text(&text)
}

#[tauri::command]
fn delete_clipboard_item(handles: State<'_, RuntimeHandles>, id: String) {
    let updated = {
        let mut hist = handles.state.clipboard_history.write().unwrap();
        hist.retain(|e| e.id != id);
        hist.clone()
    };
    handles
        .state
        .event_bus
        .publish(AppEvent::ClipboardUpdated(updated));
}

#[tauri::command]
fn clear_clipboard_history(handles: State<'_, RuntimeHandles>) {
    handles.state.clipboard_history.write().unwrap().clear();
    handles
        .state
        .event_bus
        .publish(AppEvent::ClipboardUpdated(Vec::new()));
}

#[tauri::command]
fn add_shelf_files(handles: State<'_, RuntimeHandles>, paths: Vec<String>) -> Vec<ShelfFile> {
    add_files_to_shelf(&handles.state, paths)
}

#[tauri::command]
fn remove_shelf_file(handles: State<'_, RuntimeHandles>, id: String) -> Vec<ShelfFile> {
    remove_file_from_shelf(&handles.state, &id)
}

#[tauri::command]
fn clear_shelf_files(handles: State<'_, RuntimeHandles>) -> Vec<ShelfFile> {
    clear_shelf(&handles.state)
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    open_with_shell(&path)
}

#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    reveal_file_in_explorer(&path)
}

#[tauri::command]
fn save_quick_notes(handles: State<'_, RuntimeHandles>, text: String) -> Result<(), String> {
    save_notes(&handles.state, text)
}

#[tauri::command]
fn trigger_snip() -> Result<(), String> {
    trigger_windows_snip()
}

#[tauri::command]
fn start_color_picker(handles: State<'_, RuntimeHandles>) {
    launch_eyedropper_picker(handles.state.clone());
}

#[tauri::command]
fn dismiss_notification_cmd(handles: State<'_, RuntimeHandles>, id: String) {
    dismiss_notification(&handles.state, &id);
}

#[tauri::command]
fn clear_notifications_cmd(handles: State<'_, RuntimeHandles>) {
    clear_notifications(&handles.state);
}

#[tauri::command]
fn send_test_notification(
    handles: State<'_, RuntimeHandles>,
    app_name: Option<String>,
    title: Option<String>,
    body: Option<String>,
) -> Option<NotificationItem> {
    push_notification(
        &handles.state,
        app_name.unwrap_or_else(|| "Neon Island".to_string()),
        title.unwrap_or_else(|| "Design Review Ready".to_string()),
        body.unwrap_or_else(|| "All components synced cleanly with zero regressions.".to_string()),
        None,
    )
}

#[tauri::command]
fn trigger_activity_banner(
    handles: State<'_, RuntimeHandles>,
    title: String,
    subtitle: String,
    kind: Option<String>,
    accent: Option<String>,
) {
    handles
        .state
        .event_bus
        .publish(AppEvent::ActivityTriggered(ActivityBanner {
            id: format!("act-{}", chrono::Utc::now().timestamp_millis()),
            kind: kind.unwrap_or_else(|| "custom".to_string()),
            title,
            subtitle,
            accent,
            duration_ms: 4000,
            action_path: None,
        }));
}

#[tauri::command]
fn add_calendar_event_cmd(
    handles: State<'_, RuntimeHandles>,
    title: String,
    start_iso: String,
    location: Option<String>,
    color: Option<String>,
) -> Result<CalendarSnapshot, String> {
    add_calendar_event(&handles.state, title, start_iso, location, color)
}

#[tauri::command]
fn delete_calendar_event_cmd(
    handles: State<'_, RuntimeHandles>,
    id: String,
) -> Result<CalendarSnapshot, String> {
    delete_calendar_event(&handles.state, &id)
}

#[tauri::command]
fn import_ics_text(
    handles: State<'_, RuntimeHandles>,
    ics_content: String,
) -> Result<CalendarSnapshot, String> {
    let imported = parse_ics_events(&ics_content);
    if imported.is_empty() {
        return Err("No valid VEVENT entries found in ICS data".to_string());
    }
    let mut events = handles.state.calendar.read().unwrap().events.clone();
    events.extend(imported);
    handles.state.storage.save_calendar_events(&events)?;
    let snap = CalendarSnapshot::from_events(events);
    *handles.state.calendar.write().unwrap() = snap.clone();
    handles
        .state
        .event_bus
        .publish(AppEvent::CalendarUpdated(snap.clone()));
    Ok(snap)
}

#[tauri::command]
fn focus_start(
    handles: State<'_, RuntimeHandles>,
    duration_mins: Option<u64>,
    label: Option<String>,
) {
    handles
        .focus
        .start_or_resume(&handles.state, duration_mins, label);
}

#[tauri::command]
fn focus_pause(handles: State<'_, RuntimeHandles>) {
    handles.focus.pause(&handles.state);
}

#[tauri::command]
fn focus_reset(handles: State<'_, RuntimeHandles>) {
    handles.focus.reset(&handles.state);
}

#[tauri::command]
fn open_settings_window(app: AppHandle) -> Result<(), String> {
    open_or_focus_settings(&app)
}

#[tauri::command]
fn close_settings_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.close();
    }
}

#[tauri::command]
fn toggle_island_visibility(app: AppHandle, handles: State<'_, RuntimeHandles>) {
    toggle_island(&app, &handles.state);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

fn setup_tray(app: &AppHandle, state: Arc<AppState>) -> tauri::Result<()> {
    let toggle_item = MenuItem::with_id(app, "toggle", "Show / Hide Island", true, None::<&str>)?;
    let recenter_item =
        MenuItem::with_id(app, "recenter", "Reset Position to Center", true, None::<&str>)?;
    let picker_item =
        MenuItem::with_id(app, "color_picker", "Pick Screen Color (Alt+Shift+C)", true, None::<&str>)?;
    let snip_item = MenuItem::with_id(app, "snip", "Quick Screen Snip", true, None::<&str>)?;
    let test_notif = MenuItem::with_id(
        app,
        "test_notif",
        "Send Test Notification",
        true,
        None::<&str>,
    )?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Neon Island", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_item,
            &recenter_item,
            &picker_item,
            &snip_item,
            &test_notif,
            &settings_item,
            &quit_item,
        ],
    )?;

    let state_menu = state.clone();
    let state_click = state.clone();

    let mut builder = TrayIconBuilder::with_id("neon-island-tray")
        .tooltip("Neon Island")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "toggle" => toggle_island(app, &state_menu),
            "recenter" => {
                let updated = {
                    let mut s = state_menu.settings.write().unwrap();
                    s.horizontal_offset = 0;
                    s.vertical_offset = 10;
                    s.clone()
                };
                let _ = state_menu.storage.save_settings(&updated);
                if let Some(win) = app.get_webview_window("island") {
                    position_overlay_window(&win, &updated);
                }
                state_menu
                    .event_bus
                    .publish(AppEvent::SettingsUpdated(updated));
            }
            "color_picker" => launch_eyedropper_picker(state_menu.clone()),
            "snip" => {
                let _ = trigger_windows_snip();
            }
            "test_notif" => {
                push_notification(
                    &state_menu,
                    "Neon Island".to_string(),
                    "System Ready".to_string(),
                    "Your Dynamic Island companion is running smoothly.".to_string(),
                    None,
                );
            }
            "settings" => {
                let _ = open_or_focus_settings(app);
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_island(tray.app_handle(), &state_click);
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let storage = Arc::new(Storage::new());
            let event_bus = Arc::new(EventBus::new(handle.clone()));
            let state = Arc::new(AppState::new(storage, event_bus));

            info!(
                "Neon Island initialized; config dir: {:?}",
                state.storage.base_dir()
            );

            if let Some(island_win) = app.get_webview_window("island") {
                configure_overlay_window(&island_win);
                let settings = state.settings.read().unwrap().clone();
                position_overlay_window(&island_win, &settings);

                if settings.launch_minimized {
                    let _ = island_win.hide();
                }

                // Native OS file drag-and-drop onto the island pins files into the Drop Zone Shelf
                let drop_state = state.clone();
                let drop_win = island_win.clone();
                island_win.on_window_event(move |event| {
                    if let WindowEvent::DragDrop(dd) = event {
                        match dd {
                            DragDropEvent::Enter { .. } => {
                                let _ = drop_win.emit("island://file-drag", true);
                            }
                            DragDropEvent::Leave => {
                                let _ = drop_win.emit("island://file-drag", false);
                            }
                            DragDropEvent::Drop { paths, .. } => {
                                let _ = drop_win.emit("island://file-drag", false);
                                let str_paths: Vec<String> = paths
                                    .iter()
                                    .map(|p| p.to_string_lossy().to_string())
                                    .collect();
                                if !str_paths.is_empty() {
                                    let count = str_paths.len();
                                    add_files_to_shelf(&drop_state, str_paths);
                                    drop_state.event_bus.publish(AppEvent::ActivityTriggered(
                                        ActivityBanner {
                                            id: format!(
                                                "shelf-drop-{}",
                                                chrono::Utc::now().timestamp_millis()
                                            ),
                                            kind: "shelf".to_string(),
                                            title: format!(
                                                "Pinned {} {} to Shelf",
                                                count,
                                                if count == 1 { "File" } else { "Files" }
                                            ),
                                            subtitle: "Open Shelf tab to access anytime".to_string(),
                                            accent: Some("#9B7BFF".to_string()),
                                            duration_ms: 3400,
                                            action_path: None,
                                        },
                                    ));
                                }
                            }
                            _ => {}
                        }
                    }
                });

                start_hit_test_loop(island_win.clone(), state.clone());
                start_fullscreen_watcher(island_win, state.clone());
            }

            let media = start_media_provider(state.clone());
            let controls = start_controls_provider(state.clone());
            let focus = start_focus_provider(state.clone());
            let weather_refresh = start_weather_provider(state.clone());
            start_system_provider(state.clone());
            start_spectrum_provider(state.clone());
            start_bluetooth_provider(state.clone());
            start_downloads_provider(state.clone());
            start_privacy_watcher(state.clone());
            start_hotkey_listener(state.clone());
            start_notification_provider(state.clone());
            start_calendar_provider(state.clone());
            start_clipboard_watcher(state.clone());

            setup_tray(&handle, state.clone())?;

            app.manage(RuntimeHandles {
                state,
                media,
                controls,
                focus,
                weather_refresh,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_snapshot,
            list_available_monitors,
            update_settings,
            reset_settings,
            update_capsule_rect,
            set_dragging_state,
            set_allow_keyboard_input,
            set_horizontal_offset,
            juice_random_song,
            juice_search_songs,
            media_play_pause,
            media_next,
            media_previous,
            media_seek,
            media_refresh,
            set_system_volume,
            toggle_system_mute,
            toggle_mic_mute,
            set_screen_brightness,
            refresh_controls,
            refresh_weather,
            copy_clipboard_item,
            delete_clipboard_item,
            clear_clipboard_history,
            add_shelf_files,
            remove_shelf_file,
            clear_shelf_files,
            open_path,
            reveal_path,
            save_quick_notes,
            trigger_snip,
            start_color_picker,
            dismiss_notification_cmd,
            clear_notifications_cmd,
            send_test_notification,
            trigger_activity_banner,
            add_calendar_event_cmd,
            delete_calendar_event_cmd,
            import_ics_text,
            focus_start,
            focus_pause,
            focus_reset,
            open_settings_window,
            close_settings_window,
            toggle_island_visibility,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Neon Island");
}

#[cfg(test)]
mod tests {
    use crate::core::config::AppSettings;
    use crate::providers::calendar::parse_ics_events;
    use crate::providers::juicewrld::{build_stream_url, resolve_artwork_url};
    use crate::providers::weather::wmo_condition;

    #[test]
    fn settings_sanitization_clamps_bounds() {
        let mut s = AppSettings::default();
        s.idle_width = 9999;
        s.idle_height = 5;
        s.vertical_offset = -50;
        s.system_refresh_secs = 0;
        let clean = s.sanitized();
        assert_eq!(clean.idle_width, 340);
        assert_eq!(clean.idle_height, 30);
        assert_eq!(clean.vertical_offset, 0);
        assert_eq!(clean.system_refresh_secs, 1);
    }

    #[test]
    fn ics_parser_extracts_vevent() {
        let sample = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Architecture Sync\r\nDTSTART:20261210T153000Z\r\nLOCATION:Room 4B\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let events = parse_ics_events(sample);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Architecture Sync");
        assert_eq!(events[0].location.as_deref(), Some("Room 4B"));
    }

    #[test]
    fn wmo_weather_mapping_covers_codes() {
        assert_eq!(wmo_condition(0), ("Clear Sky", "sun"));
        assert_eq!(wmo_condition(63), ("Rain", "rain"));
        assert_eq!(wmo_condition(95), ("Thunderstorm", "storm"));
    }

    #[test]
    fn juicewrld_urls_encode_and_resolve() {
        let url = build_stream_url("Compilation/Lace It (with Eminem).mp3");
        assert!(url.starts_with("https://juicewrldapi.com/juicewrld/files/download/?path="));
        assert!(url.contains("%20"));
        assert_eq!(
            resolve_artwork_url(Some("/assets/jute.webp")).as_deref(),
            Some("https://juicewrldapi.com/assets/jute.webp")
        );
    }
}
