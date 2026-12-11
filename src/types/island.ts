export interface EnabledModules {
  media: boolean;
  juiceWrld: boolean;
  controls: boolean;
  weather: boolean;
  system: boolean;
  notifications: boolean;
  calendar: boolean;
  focus: boolean;
  clipboardToast: boolean;
}

export interface SystemMetricsVisibility {
  cpu: boolean;
  ram: boolean;
  network: boolean;
  battery: boolean;
}

export interface NotificationPrefs {
  enabled: boolean;
  durationSecs: number;
  privacyMode: boolean;
  groupByApp: boolean;
  deduplicateWindowSecs: number;
}

export interface WeatherConfig {
  locationQuery: string;
  unit: "celsius" | "fahrenheit" | string;
  refreshIntervalMins: number;
  autoDetect: boolean;
}

export interface AppSettings {
  startWithWindows: boolean;
  launchMinimized: boolean;
  theme: "obsidian" | "midnight" | "carbon" | string;
  accentColor: string;
  idleWidth: number;
  idleHeight: number;
  verticalOffset: number;
  horizontalOffset: number;
  monitorIndex: number;
  hideInFullscreen: boolean;
  animationIntensity: "fluid" | "subtle" | "reduced" | string;
  performanceMode: boolean;
  systemRefreshSecs: number;
  use24hClock: boolean;
  modules: EnabledModules;
  systemMetrics: SystemMetricsVisibility;
  notifications: NotificationPrefs;
  weather: WeatherConfig;
}

export interface MediaSnapshot {
  hasSession: boolean;
  isPlaying: boolean;
  status: string;
  title: string;
  artist: string;
  album: string;
  sourceApp: string;
  artworkDataUrl: string | null;
  positionSecs: number;
  durationSecs: number;
  canPlayPause: boolean;
  canNext: boolean;
  canPrevious: boolean;
  updatedAtMs: number;
}

export interface BatteryInfo {
  present: boolean;
  percent: number;
  isCharging: boolean;
  onAcPower: boolean;
  batterySaver: boolean;
  remainingMins: number | null;
}

export interface SystemSnapshot {
  cpuPercent: number;
  ramPercent: number;
  ramUsedGb: number;
  ramTotalGb: number;
  netDownKbps: number;
  netUpKbps: number;
  battery: BatteryInfo;
  cpuHistory: number[];
  ramHistory: number[];
}

export interface HourlyForecastPoint {
  hourLabel: string;
  temperature: number;
  conditionCode: number;
  conditionIcon: string;
}

export interface WeatherSnapshot {
  available: boolean;
  location: string;
  temperature: number;
  feelsLike: number;
  high: number;
  low: number;
  humidity: number;
  windSpeed: number;
  unit: string;
  condition: string;
  conditionIcon: string;
  conditionCode: number;
  hourly: HourlyForecastPoint[];
  updatedAtIso: string;
  error: string | null;
}

export interface NotificationItem {
  id: string;
  appName: string;
  title: string;
  body: string;
  timestampMs: number;
  groupCount: number;
}

export interface CalendarEvent {
  id: string;
  title: string;
  startIso: string;
  endIso: string | null;
  location: string | null;
  color: string;
  source: string;
}

export interface CalendarSnapshot {
  events: CalendarEvent[];
  nextEvent: CalendarEvent | null;
  countdownLabel: string | null;
  minutesUntilNext: number | null;
}

export interface FocusSnapshot {
  active: boolean;
  running: boolean;
  mode: string;
  label: string;
  totalSecs: number;
  remainingSecs: number;
  completedSessions: number;
}

export interface ActivityBanner {
  id: string;
  kind: string;
  title: string;
  subtitle: string;
  accent: string | null;
  durationMs: number;
}

export interface MonitorInfo {
  index: number;
  name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  workTop: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export interface ControlsSnapshot {
  volumeAvailable: boolean;
  volume: number;
  muted: boolean;
  brightnessAvailable: boolean;
  brightness: number;
}

export interface ControlsHudEvent {
  kind: "volume" | "brightness" | string;
  value: number;
  muted: boolean;
}

export interface InitialSnapshot {
  settings: AppSettings;
  media: MediaSnapshot;
  controls: ControlsSnapshot;
  system: SystemSnapshot;
  weather: WeatherSnapshot;
  calendar: CalendarSnapshot;
  focus: FocusSnapshot;
  notifications: NotificationItem[];
  notificationAccess: string;
  isFullscreen: boolean;
}

export interface CapsuleRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface JuiceTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  era: string;
  category: string;
  length: string;
  path: string;
  streamUrl: string;
  artworkUrl: string | null;
}

export interface JuiceSearchResult {
  total: number;
  page: number;
  tracks: JuiceTrack[];
}

export type MediaSourceMode = "system" | "juice";

export type IslandMode =
  | "idle"
  | "music"
  | "expanded"
  | "notification"
  | "activity"
  | "hud"
  | "focus";

export type ExpandedTab =
  | "media"
  | "controls"
  | "weather"
  | "system"
  | "calendar"
  | "focus";
