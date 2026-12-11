import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActivityBanner,
  AppSettings,
  BluetoothSnapshot,
  CalendarSnapshot,
  CapsuleRect,
  ClipboardEntry,
  ControlsHudEvent,
  ControlsSnapshot,
  DownloadSnapshot,
  FocusSnapshot,
  InitialSnapshot,
  JuiceSearchResult,
  JuiceTrack,
  MediaSnapshot,
  MonitorInfo,
  NotificationItem,
  PrivacySnapshot,
  ShelfFile,
  SystemSnapshot,
  WeatherSnapshot,
} from "../types/island";

interface EventEnvelope<T> {
  type: string;
  payload: T;
}

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function getInitialSnapshot(): Promise<InitialSnapshot> {
  return invoke<InitialSnapshot>("get_initial_snapshot");
}

export async function listAvailableMonitors(): Promise<MonitorInfo[]> {
  return invoke<MonitorInfo[]>("list_available_monitors");
}

export async function updateSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke<AppSettings>("update_settings", { settings });
}

export async function resetSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("reset_settings");
}

export async function reportCapsuleRect(rect: CapsuleRect): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("update_capsule_rect", { rect });
}

export async function setDraggingState(dragging: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("set_dragging_state", { dragging });
}

export async function setAllowKeyboardInput(allow: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("set_allow_keyboard_input", { allow });
}

export const juiceRandomSong = () => invoke<JuiceTrack>("juice_random_song");
export const juiceSearchSongs = (
  query: string,
  category?: string,
  page?: number
) => invoke<JuiceSearchResult>("juice_search_songs", { query, category, page });

export async function setHorizontalOffset(
  offset: number,
  persist: boolean
): Promise<number> {
  return invoke<number>("set_horizontal_offset", { offset, persist });
}

export const mediaPlayPause = () => invoke<void>("media_play_pause");
export const mediaNext = () => invoke<void>("media_next");
export const mediaPrevious = () => invoke<void>("media_previous");
export const mediaSeek = (positionSecs: number) =>
  invoke<void>("media_seek", { positionSecs });
export const mediaRefresh = () => invoke<void>("media_refresh");

export const setSystemVolume = (volume: number) =>
  invoke<void>("set_system_volume", { volume: Math.round(Math.max(0, Math.min(100, volume))) });
export const toggleSystemMute = () => invoke<void>("toggle_system_mute");
export const toggleMicMute = () => invoke<void>("toggle_mic_mute");
export const setScreenBrightness = (brightness: number) =>
  invoke<void>("set_screen_brightness", {
    brightness: Math.round(Math.max(0, Math.min(100, brightness))),
  });
export const refreshControls = () => invoke<void>("refresh_controls");

export const refreshWeather = () => invoke<void>("refresh_weather");

export const copyClipboardItem = (text: string) =>
  invoke<void>("copy_clipboard_item", { text });
export const deleteClipboardItem = (id: string) =>
  invoke<void>("delete_clipboard_item", { id });
export const clearClipboardHistory = () => invoke<void>("clear_clipboard_history");

export const addShelfFiles = (paths: string[]) =>
  invoke<ShelfFile[]>("add_shelf_files", { paths });
export const removeShelfFile = (id: string) =>
  invoke<ShelfFile[]>("remove_shelf_file", { id });
export const clearShelfFiles = () => invoke<ShelfFile[]>("clear_shelf_files");
export const openPath = (path: string) => invoke<void>("open_path", { path });
export const revealPath = (path: string) => invoke<void>("reveal_path", { path });

export const saveQuickNotes = (text: string) =>
  invoke<void>("save_quick_notes", { text });

export const triggerSnip = () => invoke<void>("trigger_snip");
export const startColorPicker = () => invoke<void>("start_color_picker");

export const dismissNotification = (id: string) =>
  invoke<void>("dismiss_notification_cmd", { id });
export const clearNotifications = () => invoke<void>("clear_notifications_cmd");
export const sendTestNotification = (opts?: {
  appName?: string;
  title?: string;
  body?: string;
}) => invoke<NotificationItem | null>("send_test_notification", opts ?? {});

export const addCalendarEvent = (payload: {
  title: string;
  startIso: string;
  location?: string;
  color?: string;
}) => invoke<CalendarSnapshot>("add_calendar_event_cmd", payload);

export const deleteCalendarEvent = (id: string) =>
  invoke<CalendarSnapshot>("delete_calendar_event_cmd", { id });

export const importIcsText = (icsContent: string) =>
  invoke<CalendarSnapshot>("import_ics_text", { icsContent });

export const focusStart = (durationMins?: number, label?: string) =>
  invoke<void>("focus_start", { durationMins, label });
export const focusPause = () => invoke<void>("focus_pause");
export const focusReset = () => invoke<void>("focus_reset");

export const openSettingsWindow = () => invoke<void>("open_settings_window");
export const closeSettingsWindow = () => invoke<void>("close_settings_window");
export const toggleIslandVisibility = () => invoke<void>("toggle_island_visibility");
export const quitApp = () => invoke<void>("quit_app");

export async function subscribeIslandEvents(handlers: {
  onMedia?: (data: MediaSnapshot) => void;
  onSpectrum?: (bands: number[]) => void;
  onControls?: (data: ControlsSnapshot) => void;
  onControlsHud?: (data: ControlsHudEvent) => void;
  onSystem?: (data: SystemSnapshot) => void;
  onWeather?: (data: WeatherSnapshot) => void;
  onBluetooth?: (data: BluetoothSnapshot) => void;
  onPrivacy?: (data: PrivacySnapshot) => void;
  onDownloads?: (data: DownloadSnapshot) => void;
  onClipboard?: (entries: ClipboardEntry[]) => void;
  onShelf?: (files: ShelfFile[]) => void;
  onNotes?: (text: string) => void;
  onHotkey?: (action: string) => void;
  onFileDrag?: (dragging: boolean) => void;
  onNotification?: (data: NotificationItem) => void;
  onNotificationsCleared?: () => void;
  onCalendar?: (data: CalendarSnapshot) => void;
  onFocus?: (data: FocusSnapshot) => void;
  onActivity?: (data: ActivityBanner) => void;
  onSettings?: (data: AppSettings) => void;
  onFullscreen?: (isFs: boolean) => void;
  onCursorOutside?: () => void;
}): Promise<UnlistenFn[]> {
  if (!isTauriRuntime()) return [];
  const subs: Promise<UnlistenFn>[] = [];

  if (handlers.onMedia) {
    const fn = handlers.onMedia;
    subs.push(listen<EventEnvelope<MediaSnapshot>>("island://media", (e) => fn(e.payload.payload)));
  }
  if (handlers.onSpectrum) {
    const fn = handlers.onSpectrum;
    subs.push(listen<EventEnvelope<number[]>>("island://spectrum", (e) => fn(e.payload.payload)));
  }
  if (handlers.onControls) {
    const fn = handlers.onControls;
    subs.push(listen<EventEnvelope<ControlsSnapshot>>("island://controls", (e) => fn(e.payload.payload)));
  }
  if (handlers.onControlsHud) {
    const fn = handlers.onControlsHud;
    subs.push(listen<EventEnvelope<ControlsHudEvent>>("island://controls-hud", (e) => fn(e.payload.payload)));
  }
  if (handlers.onSystem) {
    const fn = handlers.onSystem;
    subs.push(listen<EventEnvelope<SystemSnapshot>>("island://system", (e) => fn(e.payload.payload)));
  }
  if (handlers.onWeather) {
    const fn = handlers.onWeather;
    subs.push(listen<EventEnvelope<WeatherSnapshot>>("island://weather", (e) => fn(e.payload.payload)));
  }
  if (handlers.onBluetooth) {
    const fn = handlers.onBluetooth;
    subs.push(listen<EventEnvelope<BluetoothSnapshot>>("island://bluetooth", (e) => fn(e.payload.payload)));
  }
  if (handlers.onPrivacy) {
    const fn = handlers.onPrivacy;
    subs.push(listen<EventEnvelope<PrivacySnapshot>>("island://privacy", (e) => fn(e.payload.payload)));
  }
  if (handlers.onDownloads) {
    const fn = handlers.onDownloads;
    subs.push(listen<EventEnvelope<DownloadSnapshot>>("island://downloads", (e) => fn(e.payload.payload)));
  }
  if (handlers.onClipboard) {
    const fn = handlers.onClipboard;
    subs.push(listen<EventEnvelope<ClipboardEntry[]>>("island://clipboard", (e) => fn(e.payload.payload)));
  }
  if (handlers.onShelf) {
    const fn = handlers.onShelf;
    subs.push(listen<EventEnvelope<ShelfFile[]>>("island://shelf", (e) => fn(e.payload.payload)));
  }
  if (handlers.onNotes) {
    const fn = handlers.onNotes;
    subs.push(listen<EventEnvelope<string>>("island://notes", (e) => fn(e.payload.payload)));
  }
  if (handlers.onHotkey) {
    const fn = handlers.onHotkey;
    subs.push(listen<EventEnvelope<string>>("island://hotkey", (e) => fn(e.payload.payload)));
  }
  if (handlers.onFileDrag) {
    const fn = handlers.onFileDrag;
    subs.push(listen<boolean>("island://file-drag", (e) => fn(e.payload)));
  }
  if (handlers.onNotification) {
    const fn = handlers.onNotification;
    subs.push(listen<EventEnvelope<NotificationItem>>("island://notification", (e) => fn(e.payload.payload)));
  }
  if (handlers.onNotificationsCleared) {
    const fn = handlers.onNotificationsCleared;
    subs.push(listen("island://notifications-cleared", () => fn()));
  }
  if (handlers.onCalendar) {
    const fn = handlers.onCalendar;
    subs.push(listen<EventEnvelope<CalendarSnapshot>>("island://calendar", (e) => fn(e.payload.payload)));
  }
  if (handlers.onFocus) {
    const fn = handlers.onFocus;
    subs.push(listen<EventEnvelope<FocusSnapshot>>("island://focus", (e) => fn(e.payload.payload)));
  }
  if (handlers.onActivity) {
    const fn = handlers.onActivity;
    subs.push(listen<EventEnvelope<ActivityBanner>>("island://activity", (e) => fn(e.payload.payload)));
  }
  if (handlers.onSettings) {
    const fn = handlers.onSettings;
    subs.push(listen<EventEnvelope<AppSettings>>("island://settings", (e) => fn(e.payload.payload)));
  }
  if (handlers.onFullscreen) {
    const fn = handlers.onFullscreen;
    subs.push(listen<EventEnvelope<boolean>>("island://fullscreen", (e) => fn(e.payload.payload)));
  }
  if (handlers.onCursorOutside) {
    const fn = handlers.onCursorOutside;
    subs.push(listen("island://cursor-outside", () => fn()));
  }

  return Promise.all(subs);
}
