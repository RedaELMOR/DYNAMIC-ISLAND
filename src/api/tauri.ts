import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActivityBanner,
  AppSettings,
  CalendarSnapshot,
  CapsuleRect,
  ControlsHudEvent,
  ControlsSnapshot,
  FocusSnapshot,
  InitialSnapshot,
  JuiceSearchResult,
  JuiceTrack,
  MediaSnapshot,
  MonitorInfo,
  NotificationItem,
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
export const setScreenBrightness = (brightness: number) =>
  invoke<void>("set_screen_brightness", {
    brightness: Math.round(Math.max(0, Math.min(100, brightness))),
  });
export const refreshControls = () => invoke<void>("refresh_controls");

export const refreshWeather = () => invoke<void>("refresh_weather");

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
  onControls?: (data: ControlsSnapshot) => void;
  onControlsHud?: (data: ControlsHudEvent) => void;
  onSystem?: (data: SystemSnapshot) => void;
  onWeather?: (data: WeatherSnapshot) => void;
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
  if (handlers.onControls) {
    const fn = handlers.onControls;
    subs.push(
      listen<EventEnvelope<ControlsSnapshot>>("island://controls", (e) => fn(e.payload.payload))
    );
  }
  if (handlers.onControlsHud) {
    const fn = handlers.onControlsHud;
    subs.push(
      listen<EventEnvelope<ControlsHudEvent>>("island://controls-hud", (e) => fn(e.payload.payload))
    );
  }
  if (handlers.onSystem) {
    const fn = handlers.onSystem;
    subs.push(listen<EventEnvelope<SystemSnapshot>>("island://system", (e) => fn(e.payload.payload)));
  }
  if (handlers.onWeather) {
    const fn = handlers.onWeather;
    subs.push(listen<EventEnvelope<WeatherSnapshot>>("island://weather", (e) => fn(e.payload.payload)));
  }
  if (handlers.onNotification) {
    const fn = handlers.onNotification;
    subs.push(
      listen<EventEnvelope<NotificationItem>>("island://notification", (e) => fn(e.payload.payload))
    );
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
